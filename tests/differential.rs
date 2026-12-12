//! The differential harness (#125): `setup.py` and the Rust binary side by
//! side, each in an identical temporary home with identical fake tools on
//! `PATH`, compared on exit code, stdout, stderr, and every file in home. Each
//! world is built at the same path in turn, so even launchers and receipts,
//! which embed the home path, are byte for byte the same.
//!
//! The only differences allowed are the ones the port decided on, each
//! normalized here and nowhere else:
//! - each side's temporary root appears as `<root>`;
//! - usage errors compare only their message, since the usage text around it
//!   is clap's own (and argparse's own errors, like an unknown flag, are left
//!   to `tests/cli.rs`);
//! - plans carry schema version 5 where Python wrote 4;
//! - `--divine` reports free disk space, which moves between two runs, so
//!   `available_bytes` is masked.
//!
//! The harness is deleted with the Python runtime (#139).

use hallow::archives;
use hallow::catalog::{Catalog, Entry};
use hallow::env::Env;
use hallow::files::digest;
use serde_json::{Map, json};
use std::collections::BTreeMap;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;

const ROOT: &str = env!("CARGO_MANIFEST_DIR");

/// What a machine has before a command runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Machine {
    /// An empty home and nothing on PATH.
    Empty,
    /// An empty home with every tool Hallow looks for on PATH.
    Tools,
    /// Every tool, and a home with installs, receipts, and conflicts.
    Lived,
}

/// One side's world: a root holding `home`, `bin`, and anything outside home.
struct World {
    root: PathBuf,
    home: PathBuf,
    bin: PathBuf,
}

fn write(path: &Path, data: &[u8], mode: u32) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, data).unwrap();
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).unwrap();
}

/// A fake tool: a shell script using only builtins, since PATH is `bin`.
fn tool(world: &World, name: &str, body: &str) {
    write(
        &world.bin.join(name),
        format!("#!/bin/sh\n{body}\n").as_bytes(),
        0o755,
    );
}

fn entry<'a>(catalog: &'a Catalog, id: &str) -> &'a Entry {
    catalog
        .entry(id)
        .unwrap_or_else(|| panic!("{id} is in the catalog"))
}

impl World {
    /// Build a fresh world at `root`, replacing whatever was there.
    fn new(root: &Path, machine: Machine, catalog: &Catalog, architecture: &str) -> Self {
        if root.exists() {
            std::fs::remove_dir_all(root).unwrap();
        }
        let root = root.to_path_buf();
        let (home, bin) = (root.join("home"), root.join("bin"));
        std::fs::create_dir_all(&home).unwrap();
        std::fs::create_dir(&bin).unwrap();
        let world = World { root, home, bin };
        if machine != Machine::Empty {
            world.tools(catalog);
        }
        if machine == Machine::Lived {
            world.live_in(catalog, architecture);
        }
        world
    }

    fn tools(&self, catalog: &Catalog) {
        let version = |id: &str| entry(catalog, id).version().to_string();
        tool(
            self,
            "pacman",
            "[ \"$1\" = -Qq ] || exit 2\nprintf '%s\\n' micro git-delta llama-cpp d2-bin pnpm calcurse",
        );
        let pnpm = json!([{"name": "global", "dependencies": {
            "prettier": {"version": version("prettier")},
        }}]);
        tool(
            self,
            "pnpm",
            &format!("[ \"$1\" = list ] || exit 2\nprintf '%s\\n' '{pnpm}'"),
        );
        tool(
            self,
            "uv",
            &format!(
                "printf '%s\\n' 'posting v{}' '- posting' 'harlequin v0.0.1' '- harlequin'",
                version("posting")
            ),
        );
        tool(
            self,
            "llama-cli",
            "printf 'Available devices:\\n  Vulkan0: Fake GPU (RADV)\\n'",
        );
        for name in ["flatpak", "ryogami", "ryoku-shell", "bat"] {
            tool(self, name, "exit 0");
        }
    }

    /// Deploy an archive as a binding would: payload, launchers, and a
    /// receipt of identity `version` (0 or 1).
    fn install(&self, entry: &Entry, architecture: &str, version: u8, spec: Option<&str>) {
        let base = format!(
            ".local/share/hallow/apps/{}/{}",
            entry.id(),
            entry.version()
        );
        let mut records = Map::new();
        let mut members: Vec<String> = archives::commands_for(entry, architecture)
            .unwrap()
            .into_iter()
            .map(|(_, member)| member)
            .collect();
        members.extend(
            archives::copies_for(entry)
                .into_iter()
                .map(|(name, _)| name),
        );
        members.dedup();
        for member in members {
            let name = format!("{base}/{member}");
            let data = format!("#!/bin/sh\necho {member}\n");
            write(&self.home.join(&name), data.as_bytes(), 0o755);
            records.insert(
                name,
                json!({"sha256": digest(data.as_bytes()), "mode": 0o755}),
            );
        }
        for (name, data) in archives::launchers(entry, &self.home, architecture).unwrap() {
            write(&self.home.join(&name), &data, 0o755);
            records.insert(name, json!({"sha256": digest(&data), "mode": 0o755}));
        }
        let artifact = archives::artifact_for(entry, architecture).unwrap();
        let mut receipt = json!({
            "files": records,
            "sha256": artifact["sha256"],
            "spec": spec.map(str::to_string).unwrap_or_else(|| if version == 0 {
                archives::legacy_spec(entry)
            } else {
                archives::deployment_spec(entry, architecture).unwrap()
            }),
        });
        if version == 1 {
            receipt["spec_version"] = json!(1);
        }
        write(
            &self.home.join(archives::receipt_path(entry)),
            receipt.to_string().as_bytes(),
            0o600,
        );
    }

    /// A home that has seen a few bindings, and some of its owner's own files.
    fn live_in(&self, catalog: &Catalog, architecture: &str) {
        self.install(entry(catalog, "omp"), architecture, 1, None);
        // granted has a renamed copy (assumego) and a version 0 receipt.
        self.install(entry(catalog, "granted"), architecture, 0, None);
        self.install(
            entry(catalog, "iamlive"),
            architecture,
            1,
            Some(&"0".repeat(64)),
        );
        write(
            &self.home.join(".local/bin/hadolint"),
            b"#!/bin/sh\necho mine\n",
            0o755,
        );
        write(
            &self.home.join(".local/share/hallow/pnpm/bin/cdk"),
            b"mine\n",
            0o755,
        );
        write(
            &self.home.join(".local/share/hallow/pnpm/bin/prettier"),
            b"#!/bin/sh\n",
            0o755,
        );
        write(
            &self.home.join(".zshrc"),
            b"# my own shell\nexport EDITOR=micro\n",
            0o644,
        );
        write(
            &self.home.join(".config/ryoku/user_edits/kitty/kitty.conf"),
            b"font_size 12.0",
            0o600,
        );
        let elsewhere = self.root.join("elsewhere/btop");
        std::fs::create_dir_all(&elsewhere).unwrap();
        std::os::unix::fs::symlink(&elsewhere, self.home.join(".config/btop")).unwrap();
        let bat = hallow::theme::dotfiles()
            .find(|(name, _)| name == ".config/bat/config")
            .unwrap()
            .1;
        write(&self.home.join(".config/bat/config"), bat, 0o600);
        write(
            &self.home.join(".local/share/flatpak/repo/config"),
            b"[core]\nmode=bare-user-only\n\n[remote \"flathub\"]\nurl=https://dl.flathub.org/repo/\n",
            0o644,
        );
        write(
            &self
                .home
                .join(".local/share/flatpak/app/com.bitwarden.desktop/current/active/metadata"),
            b"[Application]\nname=com.bitwarden.desktop\n",
            0o644,
        );
    }

    /// Every path under root except `bin`, with its kind, mode, and contents.
    fn snapshot(&self) -> BTreeMap<String, String> {
        let mut entries = BTreeMap::new();
        let mut stack = vec![self.root.clone()];
        while let Some(directory) = stack.pop() {
            for item in std::fs::read_dir(&directory).unwrap() {
                let path = item.unwrap().path();
                if path == self.bin {
                    continue;
                }
                let metadata = std::fs::symlink_metadata(&path).unwrap();
                let mode = metadata.permissions().mode() & 0o7777;
                let value = if metadata.file_type().is_symlink() {
                    format!("link -> {}", std::fs::read_link(&path).unwrap().display())
                } else if metadata.is_dir() {
                    stack.push(path.clone());
                    format!("dir {mode:o}")
                } else {
                    let data = std::fs::read(&path).unwrap();
                    format!("file {mode:o} {}", String::from_utf8_lossy(&data))
                };
                let name = path.strip_prefix(&self.root).unwrap().display().to_string();
                entries.insert(name, self.normalize(&value));
            }
        }
        entries
    }

    fn normalize(&self, text: &str) -> String {
        text.replace(self.root.to_str().unwrap(), "<root>")
    }
}

/// How one side's run ended, normalized for comparison.
#[derive(Debug, PartialEq, Eq)]
struct Outcome {
    code: Option<i32>,
    stdout: String,
    stderr: String,
    files: BTreeMap<String, String>,
}

/// The message of a usage error, from argparse's or clap's report.
fn usage_message(stderr: &str) -> Option<String> {
    stderr
        .lines()
        .find_map(|line| {
            line.strip_prefix("setup.py: error: ")
                .or_else(|| line.strip_prefix("error: "))
        })
        .map(str::to_string)
}

/// `"available_bytes": <digits>` with the digits masked.
fn mask_free_space(text: &str) -> String {
    let key = "\"available_bytes\": ";
    let mut out = String::new();
    let mut rest = text;
    while let Some(index) = rest.find(key) {
        out.push_str(&rest[..index + key.len()]);
        rest = rest[index + key.len()..].trim_start_matches(|c: char| c.is_ascii_digit());
        out.push_str("<free>");
    }
    out.push_str(rest);
    out
}

fn python() -> PathBuf {
    let path = std::env::var_os("PATH").unwrap_or_default();
    hallow::env::which("python3", &path).expect("python3 is needed while Python ships")
}

fn run(world: &World, program: &Path, prefix: &[&str], arguments: &[String]) -> Outcome {
    let output = Command::new(program)
        .args(prefix)
        .args(arguments)
        .env_clear()
        .env("HOME", &world.home)
        .env("PATH", &world.bin)
        .env("PYTHONDONTWRITEBYTECODE", "1")
        .current_dir(&world.root)
        .stdin(std::process::Stdio::null())
        .output()
        .unwrap();
    let stdout = world.normalize(&String::from_utf8_lossy(&output.stdout));
    let stderr = world.normalize(&String::from_utf8_lossy(&output.stderr));
    let schema = |text: &str| text.replace("\"schema_version\": 4", "\"schema_version\": 5");
    let mut files = world.snapshot();
    for value in files.values_mut() {
        *value = schema(value);
    }
    Outcome {
        code: output.status.code(),
        stdout: mask_free_space(&schema(&stdout)),
        stderr: match usage_message(&stderr) {
            Some(message) if output.status.code() == Some(2) && !stderr.contains("ERROR: ") => {
                format!("usage error: {message}")
            }
            _ => stderr,
        },
        files,
    }
}

fn args(list: &[&str]) -> Vec<String> {
    list.iter().map(|arg| arg.to_string()).collect()
}

/// The command matrix for each machine.
fn matrix(catalog: &Catalog) -> Vec<(Machine, Vec<String>)> {
    let circles: Vec<String> = catalog.circles().iter().map(|c| c.name.clone()).collect();
    let kitty = ".config/ryoku/user_edits/kitty/kitty.conf";
    let mut cases = Vec::new();
    let mut on = |machine: Machine, list: &[&str]| cases.push((machine, args(list)));

    // Read-only commands with no machine dependence.
    on(Machine::Empty, &["--validate-catalog"]);
    on(Machine::Empty, &["--grimoire"]);
    on(Machine::Empty, &["--grimoire", "--format", "json"]);
    for circle in &circles {
        on(Machine::Empty, &["--grimoire", "--circle", circle]);
        on(
            Machine::Empty,
            &["--grimoire", "--circle", circle, "--format", "json"],
        );
    }
    on(Machine::Empty, &["--completion", "bash"]);
    on(Machine::Empty, &["--completion", "zsh"]);

    // Every combination error main() raises itself.
    for list in [
        &["--scry", kitty, "--bind"][..],
        &["--scry", kitty, "--format", "json"],
        &["--scry", kitty, "--vigil"],
        &["--scry", kitty, "--replace", kitty],
        &["--scry", kitty, "--desktop"],
        &["--scry", kitty, "--completion", "bash"],
        &["--scry", kitty, "--inscribe", "plan.json"],
        &["--validate-catalog", "--grimoire"],
        &["--validate-catalog", "--only", "micro"],
        &["--validate-catalog", "--format", "text"],
        &["--validate-catalog", "--theme-only"],
        &["--bind-plan", "plan.json", "--only", "micro"],
        &["--bind-plan", "plan.json", "--bind"],
        &["--bind-plan", "plan.json", "--format", "json"],
        &["--vigil", "--bind"],
        &["--vigil", "--format", "json", "--inscribe", "plan.json"],
        &["--vigil", "--replace", ".zshrc"],
        &["--vigil", "--desktop"],
        &["--vigil", "--divine"],
        &["--divine", "--only", "micro"],
        &["--divine", "--theme-only"],
        &["--divine", "--invite", "omp"],
        &["--inscribe", "plan.json"],
        &["--format", "text", "--inscribe", "plan.json"],
        &["--only", ","],
        &["--circle", " , "],
        &["--desktop", "--apps-only"],
        &["--fixed-theme", "--apps-only"],
        &["--theme-only", "--only", "micro"],
        &["--theme-only", "--banish", "micro"],
        &["--theme-only", "--trust", "omp"],
        &["--theme-only", "--circle", "terminal"],
        &["-i"],
        &["--interactive", "--theme-only"],
    ] {
        on(Machine::Empty, list);
    }

    // Unknown names, with and without suggestions.
    for list in [
        &["--only", "mcro"][..],
        &["--summon", "mcro,granteed,zzzzzzzz"],
        &["--banish", "zzzz"],
        &["--invite", "omp,nope"],
        &["--circle", "termnal"],
    ] {
        on(Machine::Empty, list);
    }

    for machine in [Machine::Empty, Machine::Tools, Machine::Lived] {
        // Previews: the bare rite, every circle, and the narrower selections.
        on(machine, &[]);
        on(machine, &["--quiet"]);
        for circle in &circles {
            on(machine, &["--circle", circle]);
        }
        on(machine, &["--apps-only"]);
        on(machine, &["--apps-only", "--quiet"]);
        on(machine, &["--theme-only"]);
        on(machine, &["--theme-only", "--quiet"]);
        on(machine, &["--theme-only", "--replace", ".zshrc"]);
        on(
            machine,
            &["--apps-only", "--only", "omp,granted,iamlive,hadolint"],
        );
        on(
            machine,
            &[
                "--apps-only",
                "--summon",
                "omp,granted,iamlive,hadolint",
                "--invite",
                "omp,granted,iamlive,hadolint",
            ],
        );
        on(
            machine,
            &[
                "--apps-only",
                "--only",
                "prettier,aws-cdk-cli,posting,harlequin,bitwarden",
                "--trust",
                "prettier,aws-cdk-cli,posting,harlequin",
            ],
        );
        on(
            machine,
            &[
                "--apps-only",
                "--only",
                "micro,delta,llama-cpp-vulkan,d2,libreoffice,calcurse",
            ],
        );
        on(
            machine,
            &["--circle", "terminal,developer", "--banish", "micro,zellij"],
        );
        on(
            machine,
            &[
                "--desktop",
                "--only",
                "dracula-sakura-wallpaper",
                "--invite",
                "dracula-sakura-wallpaper",
            ],
        );
        // Plans, printed and inscribed.
        on(machine, &["--format", "json"]);
        on(
            machine,
            &[
                "--circle",
                "cloud",
                "--invite",
                "granted,iamlive",
                "--format",
                "json",
                "--inscribe",
                "plan.json",
            ],
        );
        on(
            machine,
            &[
                "--theme-only",
                "--format",
                "json",
                "--inscribe",
                "home/.zshrc",
            ],
        );
        // Reports.
        on(machine, &["--vigil"]);
        on(machine, &["--vigil", "--format", "json"]);
        on(
            machine,
            &[
                "--vigil",
                "--apps-only",
                "--only",
                "omp,granted,iamlive,hadolint,prettier,aws-cdk-cli,posting,bitwarden",
                "--invite",
                "omp",
            ],
        );
        on(machine, &["--divine"]);
        on(machine, &["--divine", "--format", "json"]);
        // Scrying created, unchanged, differing, unterminated, and protected files.
        on(
            machine,
            &[
                "--scry",
                ".zshrc",
                "--scry",
                kitty,
                "--scry",
                ".config/bat/config",
            ],
        );
        on(machine, &["--scry", ".config/btop/btop.conf"]);
        on(machine, &["--scry", ".config/hallow/starship.toml"]);
    }
    cases
}

#[test]
fn python_and_rust_agree() {
    let catalog = Catalog::load().unwrap();
    let architecture = Env::from_process().architecture().to_string();
    let python = python();
    let setup = Path::new(ROOT).join("setup.py");
    let setup = setup.to_str().unwrap();
    let rust = Path::new(env!("CARGO_BIN_EXE_hallow"));
    let mut differences = Vec::new();
    let mut seen = String::new();
    let cases = matrix(&catalog);
    let parent = tempfile::tempdir().unwrap();
    let root = parent.path().canonicalize().unwrap().join("world");
    for (machine, arguments) in &cases {
        let world = World::new(&root, *machine, &catalog, &architecture);
        let before = world.snapshot();
        let expected = run(&world, &python, &["-B", setup], arguments);
        let world = World::new(&root, *machine, &catalog, &architecture);
        assert_eq!(before, world.snapshot(), "identical worlds");
        let actual = run(&world, rust, &[], arguments);
        seen.push_str(&expected.stdout);
        seen.push_str(&expected.stderr);
        if expected != actual {
            differences.push(format!(
                "{machine:?} {arguments:?}\n  python: {expected:?}\n  rust:   {actual:?}"
            ));
        }
        let inscribed = arguments.iter().any(|arg| arg == "--inscribe");
        if !inscribed && expected.files != before {
            differences.push(format!("{machine:?} {arguments:?}: Python changed files"));
        }
    }
    // The machines reach every state the matrix is meant to compare.
    let missing: Vec<&str> = [
        "APP INSTALLED omp [archive]",
        "APP INSTALLED granted [archive]",
        "APP STALE-RECEIPT iamlive [archive]",
        "APP COMMAND-CONFLICT hadolint [archive]",
        "APP COMMAND-CONFLICT aws-cdk-cli [pnpm]",
        "APP INSTALLED prettier [pnpm]",
        "APP INSTALLED posting [uv]",
        "APP INSTALLED bitwarden [flatpak]",
        "APP BLOCKED omp [archive]",
        "PLAN receipt-migrate: {",
        "PLAN flathub: ",
        "PLAN dependency: ",
        "PLAN git-delta-config: ",
        "PLAN bat-cache: ",
        "PLAN desktop: <root>/home/.local/share/hallow/apps/dracula-sakura-wallpaper/",
        "PLANNED ",
        "INSTALLED micro",
        "existing d2-bin may conflict",
        "unmanaged pnpm command path conflicts",
        "command path .local/bin/hadolint conflicts",
        "PRESERVE .zshrc",
        "REPLACE .zshrc",
        "PROTECTED .config/btop/btop.conf",
        "UNCHANGED .config/bat/config",
        "FILE PROTECTED .config/btop/btop.conf",
        "MISSING (new) .zshrc",
        "DIFF .zshrc",
        "UNCHANGED .config/bat/config\n",
        "\\ No newline at end of file",
        "CHECK READY vulkan",
        "CHECK MISSING vulkan",
        "\"available_bytes\": <free>",
        "\"schema_version\": 5",
        "Plan output must be a new regular file",
        "Protected or unsuitable --diff path",
        "Unsuitable binary or control-character content",
        "usage error: --diff cannot be combined",
        "usage error: --interactive requires a terminal",
        "did you mean",
    ]
    .into_iter()
    .filter(|marker| !seen.contains(marker))
    .collect();
    assert!(missing.is_empty(), "the matrix never reached: {missing:?}");
    assert!(
        differences.is_empty(),
        "{} of {} cases differ:\n{}",
        differences.len(),
        cases.len(),
        differences.join("\n\n")
    );
}
