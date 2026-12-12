//! pnpm: global packages from `pnpm list --global --depth 0 --json`, read
//! once, and each entry's command in Hallow's managed pnpm bin.

use super::Detector;
use crate::catalog::Entry;
use crate::files::{Error, Result};
use serde_json::Value;

/// `pnpm_command`: where a pnpm entry's command lives, relative to home.
pub fn command_path(entry: &Entry) -> String {
    format!(
        ".local/share/hallow/pnpm/bin/{}",
        entry.command().unwrap_or_default()
    )
}

impl Detector<'_> {
    /// `Setup.pnpm_version`: the installed global version of `package`, if
    /// pnpm is present and reports one.
    pub fn pnpm_version(&mut self, package: &str) -> Result<Option<String>> {
        if self.executable("pnpm").is_none() {
            return Ok(None);
        }
        if self.pnpm.is_none() {
            let output = self.query(
                &["pnpm", "list", "--global", "--depth", "0", "--json"],
                "Cannot inspect pnpm global installations",
            )?;
            let report: Value = serde_json::from_str(&output.stdout)
                .map_err(|_| Error::Safety("Cannot parse pnpm global installations".to_string()))?;
            let Value::Array(items) = report else {
                return Err(Error::Safety(
                    "Unexpected pnpm global installation report".to_string(),
                ));
            };
            self.pnpm = Some(items);
        }
        let items = self.pnpm.as_deref().expect("filled above");
        Ok(items.iter().find_map(|item| {
            item.get("dependencies")?
                .as_object()?
                .get(package)?
                .get("version")?
                .as_str()
                .map(str::to_string)
        }))
    }

    /// A pnpm entry is installed when its command is an executable file in the
    /// managed bin and pnpm reports the pinned version. A command path Hallow
    /// can't safely use is not installed.
    pub(super) fn pnpm_has(&mut self, entry: &Entry) -> Result<bool> {
        let command = match self.files.target(&command_path(entry)) {
            Ok(command) => command,
            Err(Error::Safety(_)) => return Ok(false),
            Err(error) => return Err(error),
        };
        if !command.is_file() || rustix::fs::access(&command, rustix::fs::Access::EXEC_OK).is_err()
        {
            return Ok(false);
        }
        Ok(self.pnpm_version(entry.package())?.as_deref() == Some(entry.version()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::files::Files;
    use crate::managers::testing::{entry, path, tool};
    use crate::runner::{Output, RecordingRunner};
    use serde_json::json;
    use std::os::unix::fs::PermissionsExt;
    use std::path::{Path, PathBuf};

    struct Machine {
        _root: tempfile::TempDir,
        home: PathBuf,
        bin: PathBuf,
        files: Files,
    }

    /// A home and a bin holding pnpm.
    fn machine() -> Machine {
        let root = tempfile::tempdir().unwrap();
        let home = root.path().join("home");
        let bin = root.path().join("bin");
        std::fs::create_dir_all(&home).unwrap();
        std::fs::create_dir_all(&bin).unwrap();
        tool(&bin, "pnpm");
        let files = Files::new(&home, Vec::<String>::new()).unwrap();
        let home = files.home().to_path_buf();
        Machine {
            _root: root,
            home,
            bin,
            files,
        }
    }

    fn prettier() -> Entry {
        entry(json!({
            "id": "prettier", "method": "pnpm", "package": "prettier",
            "command": "prettier", "version": "3.9.10"
        }))
    }

    /// `pnpm list` reporting these global packages.
    fn listing(report: &str) -> RecordingRunner {
        let mut runner = RecordingRunner::new();
        runner.reply(
            &["pnpm", "list"],
            Output {
                stdout: report.to_string(),
                ..Output::default()
            },
        );
        runner
    }

    fn installed(version: &str) -> String {
        json!([{"name": "global", "dependencies": {"prettier": {"version": version}}}]).to_string()
    }

    fn command(home: &Path, mode: u32) -> PathBuf {
        let path = home.join(command_path(&prettier()));
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, "#!/bin/sh\n").unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(mode)).unwrap();
        path
    }

    // Ported from tests/test_pnpm_setup.py: the installed and missing states.
    #[test]
    fn the_pinned_version_with_its_command_is_installed() {
        let machine = machine();
        let vars = path(&machine.bin);
        command(&machine.home, 0o755);
        let mut runner = listing(&installed("3.9.10"));
        let mut detector = Detector::new(&machine.files, &vars, &mut runner, "x86_64");
        assert!(detector.is_installed(&prettier()).unwrap());
        assert!(detector.is_installed(&prettier()).unwrap());
        drop(detector);
        assert_eq!(
            runner.commands(),
            ["pnpm list --global --depth 0 --json"],
            "read once"
        );
    }

    #[test]
    fn another_version_is_missing() {
        let machine = machine();
        let vars = path(&machine.bin);
        command(&machine.home, 0o755);
        let mut runner = listing(&installed("0.0.1"));
        let mut detector = Detector::new(&machine.files, &vars, &mut runner, "x86_64");
        assert!(!detector.is_installed(&prettier()).unwrap());
    }

    #[test]
    fn without_a_usable_command_pnpm_is_never_asked() {
        let machine = machine();
        let vars = path(&machine.bin);
        let mut runner = listing(&installed("3.9.10"));
        let mut detector = Detector::new(&machine.files, &vars, &mut runner, "x86_64");
        assert!(!detector.is_installed(&prettier()).unwrap(), "no command");
        let path = command(&machine.home, 0o644);
        assert!(
            !detector.is_installed(&prettier()).unwrap(),
            "not executable"
        );
        std::fs::remove_file(&path).unwrap();
        std::os::unix::fs::symlink(machine.bin.join("pnpm"), &path).unwrap();
        assert!(!detector.is_installed(&prettier()).unwrap(), "a symlink");
        std::fs::remove_file(&path).unwrap();
        std::fs::create_dir(&path).unwrap();
        assert!(!detector.is_installed(&prettier()).unwrap(), "a directory");
        drop(detector);
        assert!(runner.calls.is_empty());
    }

    #[test]
    fn without_pnpm_nothing_is_installed() {
        let machine = machine();
        std::fs::remove_file(machine.bin.join("pnpm")).unwrap();
        let vars = path(&machine.bin);
        command(&machine.home, 0o755);
        let mut runner = listing(&installed("3.9.10"));
        let mut detector = Detector::new(&machine.files, &vars, &mut runner, "x86_64");
        assert_eq!(detector.pnpm_version("prettier").unwrap(), None);
        assert!(!detector.is_installed(&prettier()).unwrap());
        drop(detector);
        assert!(runner.calls.is_empty());
    }

    #[test]
    fn the_first_well_formed_report_wins() {
        let machine = machine();
        let vars = path(&machine.bin);
        let report = json!([
            "not an object",
            {"dependencies": ["not", "an", "object"]},
            {"dependencies": {"prettier": "not an object"}},
            {"dependencies": {"prettier": {"version": 3}}},
            {"dependencies": {"other": {"version": "1.0.0"}}},
            {"dependencies": {"prettier": {"version": "3.9.10"}}},
            {"dependencies": {"prettier": {"version": "9.9.9"}}}
        ]);
        let mut runner = listing(&report.to_string());
        let mut detector = Detector::new(&machine.files, &vars, &mut runner, "x86_64");
        assert_eq!(
            detector.pnpm_version("prettier").unwrap().as_deref(),
            Some("3.9.10")
        );
        assert_eq!(detector.pnpm_version("missing").unwrap(), None);
    }

    #[test]
    fn unreadable_reports_stop() {
        for (code, report, message) in [
            (1, "[]", "Cannot inspect pnpm global installations"),
            (0, "not json", "Cannot parse pnpm global installations"),
            (0, "{}", "Unexpected pnpm global installation report"),
        ] {
            let machine = machine();
            let vars = path(&machine.bin);
            let mut runner = RecordingRunner::new();
            runner.reply(
                &["pnpm"],
                Output {
                    code,
                    stdout: report.to_string(),
                    ..Output::default()
                },
            );
            let mut detector = Detector::new(&machine.files, &vars, &mut runner, "x86_64");
            let error = detector.pnpm_version("prettier").unwrap_err();
            assert_eq!(error.to_string(), message);
        }
    }
}
