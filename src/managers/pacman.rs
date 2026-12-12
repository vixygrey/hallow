//! pacman: `pacman -Qq`, read once, plus each entry's runtime libraries and
//! the Vulkan marker for llama.cpp.

use super::Detector;
use crate::catalog::Entry;
use crate::files::Result;
use crate::pyfmt;
use std::collections::BTreeSet;

/// Written only after llama.cpp's Vulkan smoke check passes (#128).
pub const VULKAN_MARKER: &str = ".local/state/hallow/vulkan-verified";

impl Detector<'_> {
    /// `Setup.pacman_installed`: every installed pacman package, read once.
    /// Without pacman, nothing is installed.
    pub fn pacman_installed(&mut self) -> Result<&BTreeSet<String>> {
        if self.pacman.is_none() {
            let mut packages = BTreeSet::new();
            if self.executable("pacman").is_some() {
                let output =
                    self.query(&["pacman", "-Qq"], "Cannot read installed pacman packages")?;
                packages = pyfmt::splitlines(&output.stdout)
                    .into_iter()
                    .map(str::to_string)
                    .collect();
            }
            self.pacman = Some(packages);
        }
        Ok(self.pacman.as_ref().expect("filled above"))
    }

    /// A pacman entry is installed when its package and every runtime library
    /// are. llama.cpp's Vulkan build also needs the marker its smoke check
    /// writes, since the package alone doesn't prove the GPU backend works.
    pub(super) fn pacman_has(&mut self, entry: &Entry) -> Result<bool> {
        let installed = self.pacman_installed()?;
        if !installed.contains(entry.package())
            || entry
                .runtime_libs()
                .iter()
                .any(|library| !installed.contains(*library))
        {
            return Ok(false);
        }
        if entry.id() == "llama-cpp-vulkan" {
            return Ok(self.files.target(VULKAN_MARKER)?.is_file());
        }
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::files::Files;
    use crate::managers::testing::{entry, path, tool};
    use crate::runner::{Output, RecordingRunner};
    use serde_json::json;

    fn listing(packages: &str) -> RecordingRunner {
        let mut runner = RecordingRunner::new();
        runner.reply(
            &["pacman", "-Qq"],
            Output {
                stdout: packages.to_string(),
                ..Output::default()
            },
        );
        runner
    }

    fn package(id: &str, package: &str, libraries: &[&str]) -> Entry {
        entry(json!({"id": id, "method": "pacman", "package": package, "runtime_libs": libraries}))
    }

    #[test]
    fn packages_and_runtime_libraries_must_all_be_installed() {
        let root = tempfile::tempdir().unwrap();
        tool(root.path(), "pacman");
        let files = Files::new(root.path(), Vec::<String>::new()).unwrap();
        let vars = path(root.path());
        let mut runner = listing("calcurse\nbat\r\nripgrep\n");
        let mut detector = Detector::new(&files, &vars, &mut runner, "x86_64");
        for (entry, expected) in [
            (package("bat", "bat", &[]), true),
            (package("ripgrep", "ripgrep", &[]), true),
            (package("fd", "fd", &[]), false),
            (package("calcurse", "calcurse", &["python-httplib2"]), false),
        ] {
            assert_eq!(
                detector.is_installed(&entry).unwrap(),
                expected,
                "{entry:?}"
            );
        }
        drop(detector);
        assert_eq!(runner.commands(), ["pacman -Qq"], "read once");
    }

    #[test]
    fn without_pacman_nothing_is_installed_and_nothing_runs() {
        let root = tempfile::tempdir().unwrap();
        let files = Files::new(root.path(), Vec::<String>::new()).unwrap();
        let vars = path(root.path());
        let mut runner = listing("bat\n");
        let mut detector = Detector::new(&files, &vars, &mut runner, "x86_64");
        assert!(detector.pacman_installed().unwrap().is_empty());
        assert!(!detector.is_installed(&package("bat", "bat", &[])).unwrap());
        drop(detector);
        assert!(runner.calls.is_empty());
    }

    #[test]
    fn a_failed_listing_stops() {
        let root = tempfile::tempdir().unwrap();
        tool(root.path(), "pacman");
        let files = Files::new(root.path(), Vec::<String>::new()).unwrap();
        let vars = path(root.path());
        let mut runner = RecordingRunner::new();
        runner.reply(
            &["pacman"],
            Output {
                code: 1,
                ..Output::default()
            },
        );
        let mut detector = Detector::new(&files, &vars, &mut runner, "x86_64");
        let error = detector.pacman_installed().unwrap_err();
        assert_eq!(error.to_string(), "Cannot read installed pacman packages");
    }

    #[test]
    fn llama_cpp_vulkan_needs_its_verification_marker() {
        let root = tempfile::tempdir().unwrap();
        let home = root.path().join("home");
        let bin = root.path().join("bin");
        std::fs::create_dir_all(&home).unwrap();
        std::fs::create_dir_all(&bin).unwrap();
        tool(&bin, "pacman");
        let files = Files::new(&home, Vec::<String>::new()).unwrap();
        let vars = path(&bin);
        let llama = package("llama-cpp-vulkan", "llama.cpp", &["ggml-vulkan"]);
        let mut runner = listing("llama.cpp\nggml-vulkan\n");
        let mut detector = Detector::new(&files, &vars, &mut runner, "x86_64");
        assert!(!detector.is_installed(&llama).unwrap());
        let marker = home.join(VULKAN_MARKER);
        std::fs::create_dir_all(marker.parent().unwrap()).unwrap();
        std::fs::write(&marker, "").unwrap();
        assert!(detector.is_installed(&llama).unwrap());
        // A marker behind a symlink is refused, not trusted.
        std::fs::remove_dir_all(home.join(".local")).unwrap();
        let elsewhere = root.path().join("elsewhere");
        std::fs::create_dir_all(elsewhere.join("state/hallow")).unwrap();
        std::fs::write(elsewhere.join("state/hallow/vulkan-verified"), "").unwrap();
        std::fs::create_dir(home.join(".local")).unwrap();
        std::os::unix::fs::symlink(elsewhere.join("state"), home.join(".local/state")).unwrap();
        let error = detector.is_installed(&llama).unwrap_err();
        assert!(
            error.to_string().starts_with("Refusing symlink: "),
            "{error}"
        );
    }
}
