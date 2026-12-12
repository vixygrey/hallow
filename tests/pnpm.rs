//! Binding a pnpm entry with fake pacman, sudo, and pnpm executables, ported
//! from tests/test_pnpm_setup.py. The fakes are shell scripts the real runner
//! runs, and they remember what they installed, as the real tools would.

use hallow::bind::{Binding, LOCK};
use hallow::catalog::{Catalog, Entry};
use hallow::cli::Intent;
use hallow::env::{Env, Vars};
use hallow::fetch::FixtureFetcher;
use hallow::files::Files;
use hallow::managers::Detector;
use hallow::plan::Planner;
use hallow::report;
use hallow::runner::ProcessRunner;
use std::collections::BTreeMap;
use std::ffi::OsString;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;

// Hallow runs commands with PATH holding only the fakes, so each fake brings
// the system tools it uses.
const PACMAN: &str = r#"#!/bin/sh
PATH="$PATH:/usr/bin:/bin"
case "$*" in
  -Qq) cat '@PACKAGES@' ;;
  '-S --needed pnpm')
    echo 'pacman pnpm' >> '@CALLS@'
    echo pnpm > '@PACKAGES@'
    if [ ! -e '@BIN@/pnpm' ]; then
      cp '@PNPM_SOURCE@' '@BIN@/pnpm'
      chmod 755 '@BIN@/pnpm'
    fi ;;
  *) exit 2 ;;
esac
"#;

const SUDO: &str = "#!/bin/sh\nexec \"$@\"\n";

const PNPM: &str = r#"#!/bin/sh
PATH="$PATH:/usr/bin:/bin"
case "$*" in
  'list --global --depth 0 --json')
    if [ -f "$PNPM_HOME/installed-version" ]; then
      printf '[{"name": "global", "dependencies": {"prettier": {"version": "%s"}}}]\n' \
        "$(cat "$PNPM_HOME/installed-version")"
    else
      echo '[{"name": "global", "dependencies": {}}]'
    fi ;;
  'add --global prettier@@VERSION@')
    grep -qx pnpm '@PACKAGES@' || { echo 'pnpm pacman prerequisite is not installed' >&2; exit 1; }
    mkdir -p "$PNPM_HOME/bin"
    printf '@VERSION@' > "$PNPM_HOME/installed-version"
    printf '#!/bin/sh\necho @VERSION@\n' > "$PNPM_HOME/bin/prettier"
    chmod 755 "$PNPM_HOME/bin/prettier"
    echo 'pnpm prettier@@VERSION@' >> '@CALLS@' ;;
  *) exit 2 ;;
esac
"#;

struct Machine {
    _root: tempfile::TempDir,
    home: PathBuf,
    bin: PathBuf,
    packages: PathBuf,
    calls: PathBuf,
    env: Env,
    catalog: Catalog,
}

impl Machine {
    fn new() -> Self {
        // Resolved, so paths built here match the ones `which` returns.
        let root = tempfile::tempdir().unwrap();
        let base = root.path().canonicalize().unwrap();
        let (home, bin) = (base.join("home"), base.join("bin"));
        std::fs::create_dir(&home).unwrap();
        std::fs::create_dir(&bin).unwrap();
        let packages = base.join("pacman-packages");
        let calls = base.join("calls");
        std::fs::write(&packages, "").unwrap();
        std::fs::write(&calls, "").unwrap();
        let pnpm_source = base.join("pnpm-executable");
        let catalog = Catalog::load().unwrap();
        let version = catalog.entry("prettier").unwrap().version().to_string();
        let fill = |script: &str| {
            script
                .replace("@PACKAGES@", &packages.display().to_string())
                .replace("@CALLS@", &calls.display().to_string())
                .replace("@BIN@", &bin.display().to_string())
                .replace("@PNPM_SOURCE@", &pnpm_source.display().to_string())
                .replace("@VERSION@", &version)
        };
        for (name, script) in [("pacman", PACMAN), ("sudo", SUDO), ("pnpm", PNPM)] {
            let path = bin.join(name);
            std::fs::write(&path, fill(script)).unwrap();
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        std::fs::copy(bin.join("pnpm"), &pnpm_source).unwrap();
        let env = Env {
            home: home.clone(),
            cwd: home.clone(),
            vars: [(OsString::from("PATH"), bin.clone().into_os_string())]
                .into_iter()
                .collect(),
            euid: 1000,
            os_release: Ok("ID=cachyos\n".to_string()),
            ryoku_installed: true,
            platform: "linux".to_string(),
            machine: "x86_64".to_string(),
        };
        Machine {
            _root: root,
            home,
            bin,
            packages,
            calls,
            env,
            catalog,
        }
    }

    fn entry(&self) -> &Entry {
        self.catalog.entry("prettier").unwrap()
    }

    fn intent(trusted: bool) -> Intent {
        Intent {
            apps_only: true,
            trust: if trusted {
                ["prettier".to_string()].into()
            } else {
                Default::default()
            },
            ..Intent::default()
        }
    }

    fn files(&self) -> Files {
        Files::new(&self.home, Vec::<String>::new()).unwrap()
    }

    fn vars(&self, files: &Files) -> Vars {
        self.env.command_vars(files.home())
    }

    /// The scrying's step kinds and blockers.
    fn preview(&self, trusted: bool) -> (Vec<&'static str>, Vec<String>) {
        let (files, intent) = (self.files(), Self::intent(trusted));
        let vars = self.vars(&files);
        let mut runner = ProcessRunner;
        let detector = Detector::new(&files, &vars, &mut runner, "x86_64");
        let mut planner = Planner::new(
            detector,
            &self.env,
            &intent,
            vec![self.entry()],
            true,
            false,
            false,
        );
        planner.plan(&mut std::io::sink()).unwrap();
        let kinds = planner.steps.iter().map(|step| step.kind()).collect();
        (kinds, planner.blocks)
    }

    fn bind(&self, trusted: bool) -> Result<Vec<String>, String> {
        let (files, intent) = (self.files(), Self::intent(trusted));
        let vars = self.vars(&files);
        let binding = Binding {
            env: &self.env,
            files: &files,
            vars: &vars,
            intent: &intent,
            selected: vec![self.entry()],
            quiet: true,
            color: false,
        };
        binding
            .bind(
                &mut ProcessRunner,
                &mut FixtureFetcher::new(),
                &mut std::io::sink(),
                &mut std::io::sink(),
            )
            .map_err(|error| error.to_string())
    }

    /// What `--vigil` reports for prettier.
    fn state(&self) -> String {
        let (files, intent) = (self.files(), Self::intent(true));
        let vars = self.vars(&files);
        let mut runner = ProcessRunner;
        let mut detector = Detector::new(&files, &vars, &mut runner, "x86_64");
        let document = report::status_document(&mut detector, &intent, &[self.entry()]).unwrap();
        document["apps"][0]["state"].as_str().unwrap().to_string()
    }

    fn calls(&self) -> Vec<String> {
        let text = std::fs::read_to_string(&self.calls).unwrap();
        text.lines().map(str::to_string).collect()
    }

    fn snapshot(&self) -> BTreeMap<PathBuf, Vec<u8>> {
        fn walk(path: &Path, into: &mut BTreeMap<PathBuf, Vec<u8>>) {
            for item in std::fs::read_dir(path).unwrap() {
                let path = item.unwrap().path();
                if path.is_dir() {
                    walk(&path, into);
                } else {
                    into.insert(path.clone(), std::fs::read(&path).unwrap());
                }
            }
        }
        let mut files = BTreeMap::new();
        walk(&self.home, &mut files);
        files
    }

    fn command(&self) -> PathBuf {
        self.home.join(".local/share/hallow/pnpm/bin/prettier")
    }
}

#[test]
fn a_prettier_preview_plans_pacman_even_with_a_pnpm_binary_and_stays_read_only() {
    let machine = Machine::new();
    let before = machine.snapshot();
    let (kinds, blocks) = machine.preview(true);
    assert_eq!(kinds, ["dependency", "app"]);
    assert!(blocks.is_empty(), "{blocks:?}");
    assert_eq!(machine.snapshot(), before);
    assert!(machine.calls().is_empty());
}

#[test]
fn an_installed_pacman_pnpm_skips_the_prerequisite() {
    let machine = Machine::new();
    std::fs::write(&machine.packages, "pnpm\n").unwrap();
    let (kinds, blocks) = machine.preview(true);
    assert_eq!(kinds, ["app"]);
    assert!(blocks.is_empty(), "{blocks:?}");
}

#[test]
fn source_approval_is_independent_of_the_pnpm_prerequisite() {
    let machine = Machine::new();
    let (kinds, blocks) = machine.preview(false);
    assert_eq!(kinds[0], "dependency");
    assert_eq!(
        blocks,
        ["prettier: review https://prettier.io/ and explicitly --trust prettier"]
    );
    assert_eq!(
        machine.bind(false).unwrap_err(),
        "The omens changed since the scrying; nothing was bound (no installation was started)"
    );
    assert!(machine.calls().is_empty());
    assert!(machine.home.join(LOCK).is_file());
}

#[test]
fn a_missing_pnpm_binary_is_installed_by_the_planned_prerequisite() {
    let machine = Machine::new();
    std::fs::remove_file(machine.bin.join("pnpm")).unwrap();
    let (kinds, blocks) = machine.preview(true);
    assert_eq!(kinds[0], "dependency");
    assert!(blocks.is_empty(), "{blocks:?}");
    machine.bind(true).unwrap();
    assert_eq!(machine.calls(), ["pacman pnpm", "pnpm prettier@3.9.10"]);
    assert_eq!(machine.state(), "installed");
}

#[test]
fn an_unmanaged_pnpm_command_is_not_replaced() {
    let machine = Machine::new();
    let command = machine.command();
    std::fs::create_dir_all(command.parent().unwrap()).unwrap();
    std::fs::write(&command, "my command").unwrap();
    let (_, blocks) = machine.preview(true);
    assert!(
        blocks
            .iter()
            .any(|block| block.contains("unmanaged pnpm command path conflicts")),
        "{blocks:?}"
    );
    assert_eq!(std::fs::read_to_string(&command).unwrap(), "my command");
    assert!(machine.calls().is_empty());
    assert_eq!(machine.state(), "command-conflict");
}

#[test]
fn a_binding_installs_the_pinned_cli_where_the_user_owns_it_and_vigil_checks_its_version() {
    let machine = Machine::new();
    machine.bind(true).unwrap();
    assert_eq!(machine.calls(), ["pacman pnpm", "pnpm prettier@3.9.10"]);
    assert_eq!(machine.state(), "installed");
    let files = machine.files();
    let vars = machine.vars(&files);
    let output = Command::new("prettier")
        .arg("--version")
        .env_clear()
        .envs(&vars)
        .output()
        .unwrap();
    assert_eq!(String::from_utf8(output.stdout).unwrap().trim(), "3.9.10");
    let path = vars.get(&OsString::from("PATH")).unwrap();
    assert_eq!(
        hallow::env::which("prettier", path),
        Some(machine.command())
    );
    assert_eq!(machine.preview(true).0, Vec::<&str>::new());
    let version = machine
        .command()
        .parent()
        .unwrap()
        .with_file_name("installed-version");
    std::fs::write(version, "0.0.1").unwrap();
    assert_eq!(machine.state(), "missing");
    assert_eq!(machine.preview(true).0[0], "app");
}
