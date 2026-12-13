//! `--vigil` (#122) and `--divine` (#123): their documents, text and JSON
//! printing, and label colors.

use crate::archives;
use crate::catalog::Entry;
use crate::cli::Intent;
use crate::env::Env;
use crate::files::{Error, Result, Status};
use crate::managers::{Detector, pnpm};
use crate::pyfmt::{self, Style};
use crate::theme;
use serde_json::{Value, json};
use std::io::{IsTerminal, Write};
use std::path::Path;

/// ANSI colors for status labels in text output, keyed by the exact uppercase
/// label each line prints (`_LABEL_COLORS` in `safe_files.py`). Labels not listed
/// print uncolored.
const LABEL_COLORS: &[(&str, &str)] = &[
    ("CREATE", "32"), // green: will be written
    ("INSTALL", "32"),
    ("CONFIRMED", "32"),
    ("READY", "32"),
    ("PLANNED", "36"), // cyan: informational, already accounted for
    ("BACKUP", "36"),
    ("FONT", "36"),
    ("PRESERVE", "33"), // yellow: an acknowledged, ongoing conflict
    ("PROTECTED", "33"),
    ("MISSING", "33"),
    ("INSTALLED", "90"), // gray: steady state, nothing to do
    ("UNCHANGED", "90"),
    ("RETAINED FONT", "90"),
    ("BLOCKED", "31"), // red
    ("CONFLICT", "31"),
    ("COMMAND-CONFLICT", "31"),
];

/// A status label, wrapped in its ANSI color when stdout is a terminal.
pub fn paint(label: &str) -> String {
    paint_for(label, std::io::stdout().is_terminal())
}

/// A status label, wrapped in its ANSI color when `terminal` is true.
pub fn paint_for(label: &str, terminal: bool) -> String {
    match LABEL_COLORS.iter().find(|(name, _)| *name == label) {
        Some((_, code)) if terminal => format!("\x1b[{code}m{label}\x1b[0m"),
        _ => label.to_string(),
    }
}

/// `Setup.app_status`: one entry's state. Detection errors never stop a
/// vigil: an archive falls back to its receipt, anything else is blocked.
fn app_state(detector: &mut Detector, intent: &Intent, entry: &Entry) -> Result<&'static str> {
    let files = detector.files();
    if entry.method() == "archive" {
        if let Ok(true) = detector.is_installed(entry) {
            return Ok("installed");
        }
        match files.target(&archives::receipt_path(entry)) {
            Ok(receipt) if receipt.exists() => return Ok("stale-receipt"),
            Ok(_) => {}
            Err(Error::Safety(_)) => return Ok("stale-receipt"),
            Err(error) => return Err(error),
        }
        for (name, data) in archives::launchers(entry, files.home(), detector.architecture())? {
            if matches!(
                files.status(&name, &data, 0o755)?,
                Status::Preserve | Status::Protected
            ) {
                return Ok("command-conflict");
            }
        }
    } else {
        match detector.is_installed(entry) {
            Ok(true) => return Ok("installed"),
            Ok(false) => {}
            Err(_) => return Ok("blocked"),
        }
    }
    if entry.method() == "pnpm" {
        let conflict = match files.target(&pnpm::command_path(entry)) {
            Ok(command) if command.exists() => {
                if command.is_file() {
                    detector
                        .pnpm_version(entry.package())
                        .map(|version| version.is_none())
                } else {
                    Ok(true)
                }
            }
            Ok(_) => Ok(false),
            Err(error) => Err(error),
        };
        match conflict {
            Ok(false) => {}
            Ok(true) | Err(Error::Safety(_)) => return Ok("command-conflict"),
            Err(error) => return Err(error),
        }
    }
    if entry.third_party() && !intent.trust.contains(entry.id()) {
        return Ok("blocked");
    }
    let manager = match entry.method() {
        "pnpm" => Some("pacman"),
        method @ ("pacman" | "flatpak" | "uv") => Some(method),
        _ => None,
    };
    if manager.is_some_and(|manager| detector.executable(manager).is_none()) {
        return Ok("blocked");
    }
    Ok("missing")
}

/// `Setup.status_document`: each selected entry's state and, unless
/// `--apps-only`, each dotfile's. Reading state never writes.
pub fn status_document(
    detector: &mut Detector,
    intent: &Intent,
    selected: &[&Entry],
) -> Result<Value> {
    let mut apps = Vec::new();
    for entry in selected {
        let state = app_state(detector, intent, entry)?;
        apps.push(json!({"id": entry.id(), "method": entry.method(), "state": state}));
    }
    let mut files = Vec::new();
    if !intent.apps_only {
        for (name, data) in theme::dotfiles() {
            let state = match detector.files().status(&name, data, 0o600)? {
                Status::Create => "missing",
                Status::Mode | Status::Unchanged => "unchanged",
                Status::Preserve | Status::Replace => "preserved",
                Status::Protected => "protected",
            };
            files.push(json!({"path": name, "state": state}));
        }
    }
    Ok(json!({"apps": apps, "files": files, "kind": "status"}))
}

/// Free and total bytes of a filesystem, as `shutil.disk_usage` reports them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DiskUsage {
    pub free: u64,
    pub total: u64,
}

/// `shutil.disk_usage`: blocks available to unprivileged users, and all
/// blocks, in fragment-size units.
pub fn disk_usage(path: &Path) -> std::io::Result<DiskUsage> {
    let stats = rustix::fs::statvfs(path)?;
    Ok(DiskUsage {
        free: stats.f_bavail * stats.f_frsize,
        total: stats.f_blocks * stats.f_frsize,
    })
}

/// Whether `llama-cli --list-devices` listed a Vulkan device: a line that
/// starts, after any whitespace, with `Vulkan<digits>` and then `:`
/// (`(?m)^\s*Vulkan\d+\s*:`, where the whitespace may span lines).
pub(crate) fn lists_vulkan(output: &str) -> bool {
    let starts = std::iter::once(0).chain(output.match_indices('\n').map(|(index, _)| index + 1));
    starts.into_iter().any(|start| {
        let rest = output[start..].trim_start_matches(pyfmt::isspace);
        let Some(rest) = rest.strip_prefix("Vulkan") else {
            return false;
        };
        let digits = rest.trim_start_matches(|c: char| c.is_ascii_digit());
        digits.len() < rest.len() && digits.trim_start_matches(pyfmt::isspace).starts_with(':')
    })
}

const VULKAN_REMEDIATION: &str =
    "Install the Vulkan llama.cpp selection and confirm a working Ryoku/CachyOS GPU driver.";

/// `Setup.doctor_document` (`--divine`): whether this machine can bind. The
/// Vulkan probe runs `llama-cli --list-devices` with a throwaway cache, and
/// `space` reports disk usage for `/` and home.
pub fn doctor_document(
    detector: &mut Detector,
    env: &Env,
    space: &mut dyn FnMut(&Path) -> std::io::Result<DiskUsage>,
) -> Result<Value> {
    let mut checks = Vec::new();
    let mut check = |id: &str, ready: Option<bool>, remediation: &str, values: Value| {
        let state = match ready {
            Some(true) => "ready",
            Some(false) => "blocked",
            None => "missing",
        };
        let mut fields = json!({"id": id, "remediation": remediation, "state": state});
        if let (Value::Object(fields), Value::Object(values)) = (&mut fields, values) {
            fields.extend(values);
        }
        checks.push(fields);
    };
    let ryoku = env.ryoku_cachyos().map_err(Error::Safety)?;
    check(
        "ryoku_cachyos",
        Some(ryoku),
        "Run --apply only from Ryoku (CachyOS edition) as a non-root user.",
        json!({}),
    );
    let architecture = detector.architecture();
    check(
        "architecture",
        Some(architecture == "x86_64"),
        "Use a supported x86_64 machine; Ryoku 1.0 ships x86_64 only.",
        json!({"value": architecture}),
    );
    for (command, remediation) in [
        (
            "pacman",
            "pacman is required and ships with every Arch/CachyOS base install.",
        ),
        (
            "flatpak",
            "flatpak ships by default on Ryoku; reinstall it if missing.",
        ),
    ] {
        check(
            command,
            Some(detector.executable(command).is_some()),
            remediation,
            json!({}),
        );
    }
    check(
        "theme",
        Some(detector.executable("ryogami").is_some()),
        "Use an active Ryoku desktop session with ryogami (the wallpaper daemon) available.",
        json!({}),
    );
    let vulkan = if detector.executable("llama-cli").is_some() {
        let cache = tempfile::Builder::new()
            .prefix("hallow-llama-probe-")
            .tempdir()?;
        let output = detector.probe(
            &["llama-cli", "--list-devices"],
            &[("XDG_CACHE_HOME", cache.path().as_os_str())],
        )?;
        Some(output.code == 0 && lists_vulkan(&output.stdout))
    } else {
        None
    };
    check("vulkan", vulkan, VULKAN_REMEDIATION, json!({}));
    let home = detector.files().home().to_path_buf();
    for (id, path) in [
        ("root-space", Path::new("/")),
        ("home-space", home.as_path()),
    ] {
        let usage = space(path)?;
        check(
            id,
            Some(true),
            "Keep sufficient free space for selected apps, models, and configuration backups.",
            json!({"available_bytes": usage.free, "total_bytes": usage.total}),
        );
    }
    Ok(json!({"checks": checks, "kind": "doctor"}))
}

/// `print_report`: a document as JSON (`indent=2`, sorted keys) or as text
/// lines with painted state labels.
pub fn print_report(
    document: &Value,
    json: bool,
    color: bool,
    out: &mut dyn Write,
) -> std::io::Result<()> {
    if json {
        let text = pyfmt::to_json(document, Style::Indent2).expect("reports contain no floats");
        return writeln!(out, "{text}");
    }
    let text = |value: &Value| value.as_str().unwrap_or_default().to_string();
    let label = |value: &Value| paint_for(&text(value).to_uppercase(), color);
    if document["kind"] == "doctor" {
        for check in document["checks"].as_array().into_iter().flatten() {
            writeln!(
                out,
                "CHECK {} {}: {}",
                label(&check["state"]),
                text(&check["id"]),
                text(&check["remediation"])
            )?;
        }
        return Ok(());
    }
    for app in document["apps"].as_array().into_iter().flatten() {
        writeln!(
            out,
            "APP {} {} [{}]",
            label(&app["state"]),
            text(&app["id"]),
            text(&app["method"])
        )?;
    }
    for file in document["files"].as_array().into_iter().flatten() {
        writeln!(
            out,
            "FILE {} {}",
            label(&file["state"]),
            text(&file["path"])
        )?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::files::{Files, digest};
    use crate::runner::{Output, RecordingRunner};
    use std::ffi::OsString;
    use std::os::unix::fs::PermissionsExt;
    use std::path::{Path, PathBuf};

    const ARCH: &str = "x86_64";

    struct Machine {
        _root: tempfile::TempDir,
        home: PathBuf,
        bin: PathBuf,
        runner: RecordingRunner,
    }

    impl Machine {
        fn new() -> Self {
            let root = tempfile::tempdir().unwrap();
            let base = root.path().canonicalize().unwrap();
            let (home, bin) = (base.join("home"), base.join("bin"));
            std::fs::create_dir_all(&home).unwrap();
            std::fs::create_dir_all(&bin).unwrap();
            Machine {
                _root: root,
                home,
                bin,
                runner: RecordingRunner::new(),
            }
        }

        fn tool(&self, name: &str) {
            let path = self.bin.join(name);
            std::fs::write(&path, "#!/bin/sh\nexit 99\n").unwrap();
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        }

        fn write(&self, relative: &str, data: &[u8], mode: u32) -> PathBuf {
            let path = self.home.join(relative);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(&path, data).unwrap();
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(mode)).unwrap();
            path
        }

        /// The vigil document for `entries`, trusting `trust`.
        fn vigil(&mut self, entries: &[Entry], intent: &Intent) -> Value {
            let files = Files::new(&self.home, Vec::<String>::new()).unwrap();
            let vars = [(OsString::from("PATH"), self.bin.clone().into_os_string())]
                .into_iter()
                .collect();
            let mut detector = Detector::new(&files, &vars, &mut self.runner, ARCH);
            let selected: Vec<&Entry> = entries.iter().collect();
            status_document(&mut detector, intent, &selected).unwrap()
        }

        fn state(&mut self, entry: &Entry, trust: &[&str]) -> String {
            let intent = Intent {
                apps_only: true,
                trust: trust.iter().map(|id| id.to_string()).collect(),
                ..Intent::default()
            };
            let document = self.vigil(std::slice::from_ref(entry), &intent);
            document["apps"][0]["state"].as_str().unwrap().to_string()
        }
    }

    fn entry(fields: Value) -> Entry {
        Entry::from_raw(fields.as_object().unwrap().clone())
    }

    fn omp() -> Entry {
        entry(json!({
            "id": "omp", "method": "archive", "package": "omp", "version": "1.0",
            "source": "https://example.invalid/omp", "third_party": true,
            "artifacts": {ARCH: {"url": "https://example.invalid/omp.tar.gz",
                                 "sha256": "a".repeat(64), "commands": {"omp": "bin/omp"}}}
        }))
    }

    /// Deploy omp with a version 1 receipt, as a binding would.
    fn install_omp(machine: &Machine) {
        let entry = omp();
        let payload = b"#!/bin/sh\n";
        let member = ".local/share/hallow/apps/omp/1.0/bin/omp";
        machine.write(member, payload, 0o755);
        let mut records = serde_json::Map::new();
        records.insert(
            member.into(),
            json!({"sha256": digest(payload), "mode": 0o755}),
        );
        for (name, data) in archives::launchers(&entry, &machine.home, ARCH).unwrap() {
            machine.write(&name, &data, 0o755);
            records.insert(name, json!({"sha256": digest(&data), "mode": 0o755}));
        }
        let receipt = json!({
            "sha256": "a".repeat(64), "spec_version": 1, "files": records,
            "spec": archives::deployment_spec(&entry, ARCH).unwrap(),
        });
        machine.write(
            &archives::receipt_path(&entry),
            receipt.to_string().as_bytes(),
            0o600,
        );
    }

    // Ported from tests/test_receipt_setup.py and tests/test_safety.py.
    #[test]
    fn archives_are_installed_stale_or_in_conflict() {
        let mut machine = Machine::new();
        assert_eq!(
            machine.state(&omp(), &[]),
            "blocked",
            "a stranger not invited"
        );
        assert_eq!(machine.state(&omp(), &["omp"]), "missing");
        install_omp(&machine);
        assert_eq!(machine.state(&omp(), &[]), "installed");
        machine.write(
            ".local/share/hallow/apps/omp/1.0/bin/omp",
            b"modified",
            0o755,
        );
        assert_eq!(machine.state(&omp(), &["omp"]), "stale-receipt");
        machine.write(".local/state/hallow/receipts/omp.json", b"{broken", 0o600);
        assert_eq!(
            machine.state(&omp(), &["omp"]),
            "stale-receipt",
            "even unreadable"
        );
        std::fs::remove_file(machine.home.join(".local/state/hallow/receipts/omp.json")).unwrap();
        machine.write(".local/bin/omp", b"someone else's", 0o755);
        assert_eq!(machine.state(&omp(), &["omp"]), "command-conflict");
        let state = machine.home.join(".local/state");
        std::fs::remove_dir_all(&state).unwrap();
        std::os::unix::fs::symlink(&machine.bin, &state).unwrap();
        assert_eq!(
            machine.state(&omp(), &["omp"]),
            "stale-receipt",
            "a symlinked receipt path"
        );
    }

    fn prettier() -> Entry {
        entry(
            json!({"id": "prettier", "method": "pnpm", "package": "prettier",
                     "command": "prettier", "version": "3.9.10", "third_party": true}),
        )
    }

    // Ported from tests/test_pnpm_setup.py.
    #[test]
    fn pnpm_commands_are_installed_missing_or_in_conflict() {
        let mut machine = Machine::new();
        machine.tool("pacman");
        assert_eq!(machine.state(&prettier(), &["prettier"]), "missing");
        let command = machine.write(
            ".local/share/hallow/pnpm/bin/prettier",
            b"my command",
            0o755,
        );
        assert_eq!(
            machine.state(&prettier(), &["prettier"]),
            "command-conflict",
            "pnpm absent"
        );
        machine.tool("pnpm");
        let report = |version: &str| Output {
            stdout: json!([{"dependencies": {"prettier": {"version": version}}}]).to_string(),
            ..Output::default()
        };
        machine.runner.reply(&["pnpm", "list"], report("3.9.10"));
        assert_eq!(machine.state(&prettier(), &[]), "installed");
        machine.runner.reply(&["pnpm", "list"], report("0.0.1"));
        assert_eq!(
            machine.state(&prettier(), &["prettier"]),
            "missing",
            "another version"
        );
        machine.runner.reply(
            &["pnpm", "list"],
            Output {
                code: 1,
                ..Output::default()
            },
        );
        assert_eq!(
            machine.state(&prettier(), &["prettier"]),
            "blocked",
            "pnpm can't report"
        );
        std::fs::remove_file(&command).unwrap();
        std::fs::create_dir(&command).unwrap();
        assert_eq!(
            machine.state(&prettier(), &["prettier"]),
            "command-conflict",
            "a directory"
        );
    }

    #[test]
    fn managers_must_be_present() {
        let mut machine = Machine::new();
        let micro = entry(json!({"id": "micro", "method": "pacman", "package": "micro"}));
        assert_eq!(machine.state(&micro, &[]), "blocked", "no pacman");
        machine.tool("pacman");
        machine.runner.reply(
            &["pacman", "-Qq"],
            Output {
                stdout: "micro\n".into(),
                ..Output::default()
            },
        );
        assert_eq!(machine.state(&micro, &[]), "installed");
        let posting = entry(
            json!({"id": "posting", "method": "uv", "package": "posting", "version": "2.7.0"}),
        );
        assert_eq!(machine.state(&posting, &[]), "blocked", "no uv");
        machine.tool("uv");
        assert_eq!(machine.state(&posting, &[]), "missing");
        machine.runner.reply(
            &["pacman", "-Qq"],
            Output {
                code: 1,
                ..Output::default()
            },
        );
        assert_eq!(machine.state(&micro, &[]), "blocked", "pacman can't report");
    }

    #[test]
    fn dotfiles_report_their_state_without_writing() {
        let mut machine = Machine::new();
        machine.write(".zshrc", b"mine\n", 0o600);
        let (name, data) = theme::dotfiles().next().unwrap();
        machine.write(&name, data, 0o644);
        std::fs::create_dir_all(machine.home.join(".config")).unwrap();
        std::os::unix::fs::symlink("/nowhere", machine.home.join(".config/hallow")).unwrap();
        let document = machine.vigil(&[], &Intent::default());
        let state = |path: &str| {
            document["files"]
                .as_array()
                .unwrap()
                .iter()
                .find(|file| file["path"] == path)
                .map(|file| file["state"].as_str().unwrap().to_string())
                .unwrap()
        };
        assert_eq!(state(".zshrc"), "preserved");
        assert_eq!(state(&name), "unchanged", "a mode difference is unchanged");
        assert_eq!(state(".config/hallow/starship.toml"), "protected");
        assert_eq!(state(".config/btop/btop.conf"), "missing");
        assert_eq!(
            std::fs::read(machine.home.join(".zshrc")).unwrap(),
            b"mine\n"
        );
        assert!(!Path::new("/nowhere").exists());
        let apps_only = machine.vigil(
            &[],
            &Intent {
                apps_only: true,
                ..Intent::default()
            },
        );
        assert_eq!(apps_only["files"], json!([]));
    }

    #[test]
    fn reports_print_as_text_or_json() {
        let document = json!({
            "apps": [{"id": "omp", "method": "archive", "state": "stale-receipt"},
                     {"id": "micro", "method": "pacman", "state": "installed"}],
            "files": [{"path": ".zshrc", "state": "preserved"}],
            "kind": "status"
        });
        let print = |json: bool, color: bool| {
            let mut out = Vec::new();
            print_report(&document, json, color, &mut out).unwrap();
            String::from_utf8(out).unwrap()
        };
        assert_eq!(
            print(false, false),
            "APP STALE-RECEIPT omp [archive]\nAPP INSTALLED micro [pacman]\nFILE PRESERVED .zshrc\n"
        );
        assert!(print(false, true).contains("APP \x1b[90mINSTALLED\x1b[0m micro"));
        assert!(print(true, true).starts_with("{\n  \"apps\": [\n    {\n      \"id\": \"omp\","));
    }

    #[test]
    fn known_labels_are_colored_only_on_a_terminal() {
        assert_eq!(paint_for("BACKUP", true), "\x1b[36mBACKUP\x1b[0m");
        assert_eq!(paint_for("BLOCKED", true), "\x1b[31mBLOCKED\x1b[0m");
        assert_eq!(paint_for("BACKUP", false), "BACKUP");
    }

    #[test]
    fn unknown_labels_are_never_colored() {
        assert_eq!(paint_for("APP", true), "APP");
        assert_eq!(paint_for("backup", true), "backup");
    }
}
