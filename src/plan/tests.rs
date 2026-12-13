//! The planner on machines the golden previews can't reach: tools on PATH,
//! files already in home, and nonstandard XDG directories.

use super::*;
use crate::env::Vars;
use crate::files::Files;
use crate::runner::{Output, RecordingRunner};
use serde_json::json;
use std::ffi::OsString;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;

const ARCH: &str = "x86_64";

struct Machine {
    _root: tempfile::TempDir,
    home: PathBuf,
    bin: PathBuf,
    env: Env,
    runner: RecordingRunner,
}

/// What a plan printed and decided.
struct Plan {
    out: String,
    steps: Vec<String>,
    blocks: Vec<String>,
    preserved: Vec<String>,
}

impl Machine {
    fn new() -> Self {
        let root = tempfile::tempdir().unwrap();
        let home = root.path().canonicalize().unwrap().join("home");
        let bin = root.path().canonicalize().unwrap().join("bin");
        std::fs::create_dir_all(&home).unwrap();
        std::fs::create_dir_all(&bin).unwrap();
        let vars: Vars = [(OsString::from("PATH"), bin.clone().into_os_string())]
            .into_iter()
            .collect();
        let env = Env {
            home: home.clone(),
            cwd: home.clone(),
            vars,
            euid: 1000,
            os_release: Ok(String::new()),
            ryoku_installed: false,
            platform: "linux".to_string(),
            machine: ARCH.to_string(),
        };
        Machine {
            _root: root,
            home,
            bin,
            env,
            runner: RecordingRunner::new(),
        }
    }

    /// Put `name` on PATH; the recording runner answers for it.
    fn tool(&mut self, name: &str) -> &mut Self {
        let path = self.bin.join(name);
        std::fs::write(&path, "#!/bin/sh\nexit 99\n").unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        self
    }

    /// pacman on PATH, reporting these packages.
    fn pacman(&mut self, packages: &str) -> &mut Self {
        self.tool("pacman");
        self.runner.reply(
            &["pacman", "-Qq"],
            Output {
                stdout: packages.to_string(),
                ..Output::default()
            },
        );
        self
    }

    fn write(&self, relative: &str, data: &[u8]) -> PathBuf {
        let path = self.home.join(relative);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, data).unwrap();
        path
    }

    fn plan(&mut self, entries: &[Entry], intent: &Intent, quiet: bool) -> Result<Plan> {
        let files = Files::new(&self.home, &intent.replace)?;
        let vars = self.env.command_vars(files.home());
        let detector = Detector::new(&files, &vars, &mut self.runner, ARCH);
        let mut planner = Planner::new(
            detector,
            &self.env,
            intent,
            entries.iter().collect(),
            quiet,
            false,
            false,
        );
        let mut out = Vec::new();
        planner.plan(&mut out)?;
        Ok(Plan {
            out: String::from_utf8(out).unwrap(),
            steps: planner
                .steps
                .iter()
                .filter(|step| step.kind() != "file")
                .map(|step| {
                    format!("{} {}", step.kind(), step.payload())
                        .trim_end()
                        .to_string()
                })
                .collect(),
            blocks: planner.blocks.clone(),
            preserved: planner.preserved.clone(),
        })
    }
}

fn apps() -> Intent {
    Intent {
        apps_only: true,
        ..Intent::default()
    }
}

fn entry(fields: Value) -> Entry {
    let mut base = json!({
        "name": "Test", "source": "https://example.invalid/docs",
        "notes": "Test entry.", "third_party": false
    });
    base.as_object_mut()
        .unwrap()
        .extend(fields.as_object().unwrap().clone());
    Entry::from_raw(base.as_object().unwrap().clone())
}

fn pacman_entry(id: &str, package: &str, libraries: &[&str]) -> Entry {
    entry(json!({"id": id, "method": "pacman", "package": package, "runtime_libs": libraries}))
}

#[test]
fn installed_entries_and_prerequisites() {
    let mut machine = Machine::new();
    machine.pacman("micro\n");
    let entries = [
        pacman_entry("micro", "micro", &[]),
        pacman_entry("calcurse", "calcurse", &["python-httplib2"]),
        pacman_entry("httplib2", "python-httplib2", &[]),
    ];
    let plan = machine.plan(&entries, &apps(), false).unwrap();
    assert_eq!(
        plan.out,
        "INSTALLED micro\n\
         PLANNED httplib2 as a prerequisite\n\
         PLAN dependency: python-httplib2\n\
         INSTALL calcurse via pacman: calcurse\n\
         The scrying shows 2 actions, 0 blockers, 0 preserved conflicts. Nothing is bound yet.\n"
    );
    let quiet = machine.plan(&entries, &apps(), true).unwrap();
    assert!(!quiet.out.contains("INSTALLED"), "--quiet");
    assert!(
        quiet.out.contains("PLANNED"),
        "prerequisites print even when quiet"
    );
    assert_eq!(machine.runner.commands(), ["pacman -Qq", "pacman -Qq"]);
}

#[test]
fn d2_bin_and_libreoffice_wrappers_block() {
    let mut machine = Machine::new();
    machine.pacman("d2-bin\n");
    let d2 = pacman_entry("d2", "d2", &[]);
    let libreoffice = pacman_entry("libreoffice", "libreoffice-fresh", &[]);
    machine.write(".local/bin/soffice", b"#!/bin/sh\n");
    let plan = machine
        .plan(&[d2, libreoffice.clone()], &apps(), false)
        .unwrap();
    assert_eq!(
        plan.blocks,
        [
            "d2: existing d2-bin may conflict with pacman d2; review and remove it manually before applying",
            "libreoffice: .local/bin/soffice shadows the pacman command; review it manually before applying",
        ]
    );
    std::fs::remove_dir_all(machine.home.join(".local")).unwrap();
    std::fs::create_dir(machine.home.join(".local")).unwrap();
    std::os::unix::fs::symlink(&machine.bin, machine.home.join(".local/bin")).unwrap();
    let plan = machine.plan(&[libreoffice], &apps(), false).unwrap();
    let refusing = format!(
        "libreoffice: Refusing symlink: {}",
        machine.home.join(".local/bin").display()
    );
    assert_eq!(plan.blocks, [refusing.clone(), refusing]);
}

#[test]
fn delta_configures_git_even_when_installed() {
    let mut machine = Machine::new();
    machine.pacman("git-delta\n");
    let plan = machine
        .plan(&[pacman_entry("delta", "git-delta", &[])], &apps(), false)
        .unwrap();
    assert_eq!(plan.steps, ["git-delta-config"]);
    assert!(plan.out.contains("PLAN git-delta-config: \n"));
}

#[test]
fn strangers_must_be_invited() {
    let mut machine = Machine::new();
    machine.pacman("");
    let stranger = entry(json!({"id": "stranger", "method": "pacman",
                                "package": "stranger", "third_party": true}));
    let plan = machine
        .plan(std::slice::from_ref(&stranger), &apps(), false)
        .unwrap();
    assert_eq!(
        plan.blocks,
        ["stranger: review https://example.invalid/docs and explicitly --trust stranger"]
    );
    let invited = Intent {
        trust: ["stranger".to_string()].into(),
        ..apps()
    };
    assert!(
        machine
            .plan(&[stranger], &invited, false)
            .unwrap()
            .blocks
            .is_empty()
    );
}

#[test]
fn flathub_is_added_once_or_refused_when_unexpected() {
    let mut machine = Machine::new();
    machine.tool("flatpak");
    let apps_list = [
        entry(json!({"id": "a", "method": "flatpak", "package": "org.example.A"})),
        entry(json!({"id": "b", "method": "flatpak", "package": "org.example.B"})),
    ];
    let plan = machine.plan(&apps_list, &apps(), false).unwrap();
    let kinds: Vec<&str> = plan
        .steps
        .iter()
        .map(|step| step.split(' ').next().unwrap())
        .collect();
    assert_eq!(kinds, ["flathub", "app", "app"], "Flathub is added once");
    assert!(plan.blocks.is_empty());
    let config = ".local/share/flatpak/repo/config";
    machine.write(
        config,
        b"[remote \"flathub\"]\nurl=https://dl.flathub.org/repo\n",
    );
    let plan = machine.plan(&apps_list, &apps(), false).unwrap();
    assert!(plan.blocks.is_empty() && !plan.steps.contains(&"flathub".to_string()));
    machine.write(
        config,
        b"[remote \"flathub\"]\nurl=https://example.invalid/\n",
    );
    let plan = machine.plan(&apps_list[..1], &apps(), false).unwrap();
    assert_eq!(
        plan.blocks,
        ["User flathub remote has an unexpected URL; refusing to use or replace it"]
    );
    machine.write(config, b"url=x\n");
    let plan = machine.plan(&apps_list[..1], &apps(), false).unwrap();
    assert!(
        plan.blocks[0]
            .starts_with("Cannot inspect user Flatpak remotes: File contains no section headers.")
    );
}

#[test]
fn pnpm_needs_pacman_pnpm_and_a_free_command_path() {
    let mut machine = Machine::new();
    machine.pacman("pnpm\n");
    machine.runner.reply(
        &["pnpm", "list"],
        Output {
            stdout: "[]".to_string(),
            ..Output::default()
        },
    );
    let prettier = entry(
        json!({"id": "prettier", "method": "pnpm", "package": "prettier",
                                "command": "prettier", "version": "3.9.10"}),
    );
    let plan = machine
        .plan(std::slice::from_ref(&prettier), &apps(), false)
        .unwrap();
    assert_eq!(
        plan.blocks,
        ["prettier: installed pnpm executable is unavailable"]
    );
    machine.tool("pnpm");
    let command = machine.write(".local/share/hallow/pnpm/bin/prettier", b"my command");
    let plan = machine
        .plan(std::slice::from_ref(&prettier), &apps(), false)
        .unwrap();
    assert_eq!(
        plan.blocks,
        [format!(
            "prettier: unmanaged pnpm command path conflicts: {}",
            command.display()
        )]
    );
    assert_eq!(std::fs::read(&command).unwrap(), b"my command");
    let mut fresh = Machine::new();
    fresh.pacman("").tool("pnpm");
    fresh.runner.reply(
        &["pnpm"],
        Output {
            code: 1,
            ..Output::default()
        },
    );
    fresh.write(".local/share/hallow/pnpm/bin/prettier", b"x");
    let plan = fresh.plan(&[prettier], &apps(), false).unwrap();
    assert_eq!(plan.steps[0], "dependency pnpm");
    assert_eq!(
        plan.blocks,
        ["prettier: Cannot inspect pnpm global installations"]
    );
}

#[test]
fn uv_is_a_prerequisite_when_missing() {
    let mut machine = Machine::new();
    machine.pacman("");
    let posting =
        entry(json!({"id": "posting", "method": "uv", "package": "posting", "version": "2.7.0"}));
    let plan = machine
        .plan(std::slice::from_ref(&posting), &apps(), false)
        .unwrap();
    assert_eq!(plan.steps[0], "dependency uv");
    machine.tool("uv");
    let plan = machine.plan(&[posting], &apps(), false).unwrap();
    assert_eq!(plan.steps.len(), 1, "{:?}", plan.steps);
    assert!(
        plan.steps[0].starts_with("app {'name': 'Test'"),
        "the app step prints the entry"
    );
}

fn archive_entry() -> Entry {
    entry(json!({
        "id": "tool", "method": "archive", "package": "tool", "version": "1.0.0",
        "artifacts": {ARCH: {"url": "https://example.invalid/tool.tar.gz",
                             "sha256": "a".repeat(64), "commands": {"tool": "bin/tool"}}}
    }))
}

#[test]
fn archive_launchers_must_be_free() {
    let mut machine = Machine::new();
    let path = machine.write(".local/bin/tool", b"someone else's\n");
    let plan = machine.plan(&[archive_entry()], &apps(), false).unwrap();
    assert_eq!(
        plan.blocks,
        ["tool: command path .local/bin/tool conflicts; explicitly --replace it or skip the app"]
    );
    let replace = Intent {
        replace: [".local/bin/tool".to_string()].into(),
        ..apps()
    };
    assert!(
        machine
            .plan(&[archive_entry()], &replace, false)
            .unwrap()
            .blocks
            .is_empty()
    );
    assert_eq!(std::fs::read(path).unwrap(), b"someone else's\n");
}

#[test]
fn an_archive_without_an_artifact_stops() {
    let mut machine = Machine::new();
    let mut fields = archive_entry().raw().clone();
    fields["artifacts"] = json!({"aarch64": {"url": "x", "sha256": "a".repeat(64)}});
    let error = machine
        .plan(&[Entry::from_raw(fields)], &apps(), false)
        .err()
        .unwrap();
    assert_eq!(error.to_string(), "tool: no verified artifact for x86_64");
}

#[test]
fn version_0_receipts_plan_a_migration() {
    let mut machine = Machine::new();
    let tool = archive_entry();
    let payload = b"#!/bin/sh\n";
    let member = machine.write(".local/share/hallow/apps/tool/1.0.0/bin/tool", payload);
    std::fs::set_permissions(&member, std::fs::Permissions::from_mode(0o755)).unwrap();
    let receipt = json!({
        "sha256": "a".repeat(64),
        "spec": archives::legacy_spec(&tool),
        "files": {".local/share/hallow/apps/tool/1.0.0/bin/tool":
                  {"sha256": crate::files::digest(payload), "mode": 0o755}}
    });
    machine.write(
        ".local/state/hallow/receipts/tool.json",
        receipt.to_string().as_bytes(),
    );
    let plan = machine
        .plan(std::slice::from_ref(&tool), &apps(), false)
        .unwrap();
    let expected = format!(
        "PLAN receipt-migrate: {}\n",
        pyfmt::repr_value(&Value::Object(tool.raw().clone())).unwrap()
    );
    assert!(plan.out.starts_with("INSTALLED tool\n"), "{}", plan.out);
    assert!(plan.out.contains(&expected), "{}", plan.out);
}

#[test]
fn theme_files_preserve_conflicts_and_replace_only_when_named() {
    let mut machine = Machine::new();
    machine.write(".zshrc", b"mine\n");
    let theme = Intent::default();
    let plan = machine.plan(&[], &theme, false).unwrap();
    assert!(plan.out.contains("\nPRESERVE .zshrc\n"));
    assert_eq!(plan.preserved, [".zshrc"]);
    let replace = Intent {
        replace: [".zshrc".to_string()].into(),
        ..Intent::default()
    };
    let plan = machine.plan(&[], &replace, false).unwrap();
    assert!(plan.out.contains("\nREPLACE .zshrc\n") && plan.preserved.is_empty());
    let (name, data) = theme::dotfiles().next().unwrap();
    machine.write(&name, data);
    std::fs::set_permissions(
        machine.home.join(&name),
        std::fs::Permissions::from_mode(0o600),
    )
    .unwrap();
    let quiet = machine.plan(&[], &theme, true).unwrap();
    assert!(!quiet.out.contains(&name), "--quiet hides unchanged files");
    let loud = machine.plan(&[], &theme, false).unwrap();
    assert!(loud.out.starts_with(&format!("UNCHANGED {name}\n")));
}

#[test]
fn nonstandard_xdg_directories_block_the_theme() {
    let mut machine = Machine::new();
    let blocked = |machine: &mut Machine, name: &str, value: &str| {
        machine.env.vars.insert(name.into(), value.into());
        let plan = machine.plan(&[], &Intent::default(), false).unwrap();
        machine.env.vars.remove(OsStr::new(name));
        plan.blocks
    };
    let config =
        "XDG_CONFIG_HOME is nonstandard; refusing to deploy configuration to the wrong location";
    assert_eq!(
        blocked(&mut machine, "XDG_CONFIG_HOME", "/elsewhere"),
        [config]
    );
    let home = machine.home.display().to_string();
    assert!(blocked(&mut machine, "XDG_CONFIG_HOME", &format!("{home}/.config/")).is_empty());
    assert!(
        blocked(&mut machine, "XDG_CONFIG_HOME", "./.config").is_empty(),
        "relative to cwd"
    );
    assert!(
        blocked(&mut machine, "XDG_CONFIG_HOME", "").is_empty(),
        "empty is unset"
    );
    std::os::unix::fs::symlink(machine.home.join(".local"), machine.bin.join("data")).unwrap();
    std::fs::create_dir_all(machine.home.join(".local/share")).unwrap();
    let through_link = format!("{}/data/share", machine.bin.display());
    assert!(
        blocked(&mut machine, "XDG_DATA_HOME", &through_link).is_empty(),
        "same place"
    );
    assert_eq!(
        blocked(&mut machine, "XDG_DATA_HOME", &format!("{home}/.local")),
        ["XDG_DATA_HOME is nonstandard; refusing to deploy configuration to the wrong location"]
    );
}

#[test]
fn bat_on_path_rebuilds_its_cache() {
    let mut machine = Machine::new();
    assert!(
        !machine
            .plan(&[], &Intent::default(), false)
            .unwrap()
            .steps
            .contains(&"bat-cache".to_string())
    );
    machine.tool("bat");
    let plan = machine.plan(&[], &Intent::default(), false).unwrap();
    assert_eq!(plan.steps, ["bat-cache"]);
    assert!(plan.out.contains("\nPLAN bat-cache: \n"));
}

#[test]
fn bad_prerequisites_stop() {
    let mut machine = Machine::new();
    machine.pacman("");
    let bad = pacman_entry("bad", "bad", &["Not A Package"]);
    let error = machine.plan(&[bad], &apps(), false).err().unwrap();
    assert_eq!(
        error.to_string(),
        "Implicit prerequisites must be pacman package names: Not A Package"
    );
}

fn fixed() -> Intent {
    Intent {
        theme_only: true,
        fixed_theme: true,
        ..Intent::default()
    }
}

/// The fixed-theme steps of a plan.
fn fixed_theme_steps(plan: &Plan) -> Vec<&String> {
    plan.steps
        .iter()
        .filter(|step| step.starts_with("fixed-theme"))
        .collect()
}

#[test]
fn the_fixed_theme_needs_the_ryoku_shell() {
    let mut machine = Machine::new();
    let plan = machine.plan(&[], &fixed(), false).unwrap();
    assert_eq!(plan.blocks, ["--fixed-theme requires the Ryoku shell"]);
    machine.tool("ryoku-shell");
    let plan = machine.plan(&[], &fixed(), false).unwrap();
    assert!(plan.blocks.is_empty(), "{:?}", plan.blocks);
    let [step] = fixed_theme_steps(&plan)[..] else {
        panic!("{:?}", plan.steps);
    };
    assert!(
        step.starts_with("fixed-theme {'name': 'Estate', 'roles': {'primary': '#a99bd8', 'primaryText': '#14060b', "),
        "{step}"
    );
}

#[test]
fn a_different_palette_under_the_name_is_preserved() {
    let mut machine = Machine::new();
    machine.tool("ryoku-shell");
    let scheme = machine.write(
        ".local/share/ryoku/themes/Estate/scheme.json",
        br##"{"dark":{"mPrimary":"#abcdef"}}"##,
    );
    let plan = machine.plan(&[], &fixed(), false).unwrap();
    assert_eq!(
        plan.blocks,
        [
            ".local/share/ryoku/themes/Estate already exists with different content; preserving the existing palette"
        ]
    );
    assert!(fixed_theme_steps(&plan).is_empty());
    assert_eq!(
        std::fs::read(scheme).unwrap(),
        br##"{"dark":{"mPrimary":"#abcdef"}}"##
    );
}

#[test]
fn a_saved_and_selected_palette_is_installed() {
    let mut machine = Machine::new();
    machine.tool("ryoku-shell");
    crate::theme::ryoku::tests::save_theme(
        &machine.home.join(".local/share/ryoku/themes/Estate"),
        &ryoku::roles().unwrap(),
    );
    let settings = ".config/ryoku/ryogami.json";
    machine.write(
        settings,
        br#"{"theme": {"policy": "fixed", "staticTheme": "Estate"}}"#,
    );
    let plan = machine.plan(&[], &fixed(), false).unwrap();
    assert!(
        plan.out
            .contains("\nINSTALLED Ryoku fixed palette Estate\n"),
        "{}",
        plan.out
    );
    assert!(fixed_theme_steps(&plan).is_empty());
    for (data, planned) in [
        (
            &br#"{"theme": {"policy": "dynamic", "staticTheme": "Estate"}}"#[..],
            true,
        ),
        (&b"{not json"[..], true),
        (&br#"{"theme": ["fixed"]}"#[..], true),
    ] {
        machine.write(settings, data);
        let plan = machine.plan(&[], &fixed(), false).unwrap();
        assert_eq!(!fixed_theme_steps(&plan).is_empty(), planned);
    }
    machine.write(settings, &vec![b' '; 70000]);
    let plan = machine.plan(&[], &fixed(), false).unwrap();
    assert_eq!(plan.blocks.len(), 1);
    assert!(
        plan.blocks[0].starts_with("--fixed-theme: File exceeds 65536 bytes: "),
        "{:?}",
        plan.blocks
    );
}
