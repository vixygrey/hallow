//! uv: installed tools from `uv tool list`, read once.

use super::Detector;
use crate::catalog::Entry;
use crate::files::Result;
use crate::pyfmt;

/// The name `uv tool list` shows for `package`: extras dropped, lowercased,
/// and underscores as dashes.
fn listed_name(package: &str) -> String {
    let base = package.split('[').next().unwrap_or_default();
    base.to_lowercase().replace('_', "-")
}

impl Detector<'_> {
    /// A uv entry is installed when uv is present and `uv tool list` has the
    /// line `<name> v<version>` for the pinned version.
    pub(super) fn uv_has(&mut self, entry: &Entry) -> Result<bool> {
        if self.executable("uv").is_none() {
            return Ok(false);
        }
        if self.uv.is_none() {
            let output = self.query(
                &["uv", "tool", "list"],
                "Cannot inspect uv tool installations",
            )?;
            let lines = pyfmt::splitlines(&output.stdout)
                .into_iter()
                .map(str::to_string)
                .collect();
            self.uv = Some(lines);
        }
        let line = format!("{} v{}", listed_name(entry.package()), entry.version());
        Ok(self.uv.as_ref().expect("filled above").contains(&line))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::files::Files;
    use crate::managers::testing::{entry, path, tool};
    use crate::runner::{Output, RecordingRunner};
    use serde_json::json;

    fn tool_entry(package: &str, version: &str) -> Entry {
        entry(json!({"id": "x", "method": "uv", "package": package, "version": version}))
    }

    #[test]
    fn listed_names_follow_uv() {
        assert_eq!(listed_name("ruff"), "ruff");
        assert_eq!(listed_name("Some_Tool[cli,extra]"), "some-tool");
        assert_eq!(listed_name("[odd]"), "");
    }

    #[test]
    fn the_pinned_version_must_be_listed() {
        let root = tempfile::tempdir().unwrap();
        tool(root.path(), "uv");
        let files = Files::new(root.path(), Vec::<String>::new()).unwrap();
        let vars = path(root.path());
        let mut runner = RecordingRunner::new();
        runner.reply(
            &["uv", "tool", "list"],
            Output {
                stdout: "posting v2.7.0\n- posting\nsome-tool v1.0.0\r\n- some-tool\n".to_string(),
                ..Output::default()
            },
        );
        let mut detector = Detector::new(&files, &vars, &mut runner, "x86_64");
        for (package, version, expected) in [
            ("posting", "2.7.0", true),
            ("posting", "2.6.0", false),
            ("Some_Tool[cli]", "1.0.0", true),
            ("ruff", "0.1.0", false),
        ] {
            let entry = tool_entry(package, version);
            assert_eq!(
                detector.is_installed(&entry).unwrap(),
                expected,
                "{package}"
            );
        }
        drop(detector);
        assert_eq!(runner.commands(), ["uv tool list"], "read once");
    }

    #[test]
    fn without_uv_nothing_is_installed_and_a_failed_listing_stops() {
        let root = tempfile::tempdir().unwrap();
        let files = Files::new(root.path(), Vec::<String>::new()).unwrap();
        let vars = path(root.path());
        let mut runner = RecordingRunner::new();
        runner.reply(
            &["uv"],
            Output {
                code: 2,
                ..Output::default()
            },
        );
        let posting = tool_entry("posting", "2.7.0");
        let mut detector = Detector::new(&files, &vars, &mut runner, "x86_64");
        assert!(!detector.is_installed(&posting).unwrap());
        tool(root.path(), "uv");
        let error = detector.is_installed(&posting).unwrap_err();
        assert_eq!(error.to_string(), "Cannot inspect uv tool installations");
    }
}
