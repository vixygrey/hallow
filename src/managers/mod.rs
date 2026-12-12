//! Package managers: pacman, flatpak, pnpm, and uv. Detection (#118) decides
//! whether an entry is already installed, reading each manager's state once
//! and never changing anything; installs arrive with #128.

pub mod flatpak;
mod pacman;
pub mod pnpm;
mod uv;

use crate::archives;
use crate::catalog::Entry;
use crate::env::{self, Vars};
use crate::files::{Error, Files, Result};
use crate::runner::{self, Output, Runner};
use std::collections::BTreeSet;
use std::ffi::OsStr;
use std::path::PathBuf;

/// Reads what the package managers have installed, caching each manager's
/// report for the rest of the rite as `Setup` does.
pub struct Detector<'a> {
    files: &'a Files,
    vars: &'a Vars,
    runner: &'a mut dyn Runner,
    /// The architecture archive artifacts are chosen for (`Env::architecture`).
    architecture: &'a str,
    pacman: Option<BTreeSet<String>>,
    pnpm: Option<Vec<serde_json::Value>>,
    uv: Option<Vec<String>>,
    /// The system flatpak installation; tests point it elsewhere.
    system_flatpak: PathBuf,
}

impl<'a> Detector<'a> {
    /// A detector for the home in `files`, running commands with `vars`
    /// (`Env::command_vars`) through `runner`, on `architecture`.
    pub fn new(
        files: &'a Files,
        vars: &'a Vars,
        runner: &'a mut dyn Runner,
        architecture: &'a str,
    ) -> Self {
        Detector {
            files,
            vars,
            runner,
            architecture,
            pacman: None,
            pnpm: None,
            uv: None,
            system_flatpak: PathBuf::from(flatpak::SYSTEM_DATA),
        }
    }

    /// The home files this detector reads.
    pub fn files(&self) -> &'a Files {
        self.files
    }

    /// The architecture archive artifacts are chosen for.
    pub fn architecture(&self) -> &'a str {
        self.architecture
    }

    /// `Setup.executable`: `name` on the command `PATH`.
    pub fn executable(&self, name: &str) -> Option<PathBuf> {
        let path = self
            .vars
            .get(OsStr::new("PATH"))
            .map(|path| path.as_os_str())
            .unwrap_or_default();
        env::which(name, path)
    }

    /// Run a read-only query, capturing its output; a failure stops with
    /// `message`.
    fn query(&mut self, argv: &[&str], message: &str) -> Result<Output> {
        let output = runner::run(self.runner, self.vars, argv, true)?;
        if output.code != 0 {
            return Err(Error::Safety(message.to_string()));
        }
        Ok(output)
    }

    /// Run `argv` capturing its output, with these variables added to the
    /// command environment, whatever its exit code.
    pub fn probe(&mut self, argv: &[&str], extra: &[(&str, &OsStr)]) -> Result<Output> {
        let mut vars = self.vars.clone();
        for (name, value) in extra {
            vars.insert((*name).into(), (*value).to_owned());
        }
        runner::run(self.runner, &vars, argv, true)
    }

    /// `Setup.is_installed`: whether `entry` is already in place.
    pub fn is_installed(&mut self, entry: &Entry) -> Result<bool> {
        match entry.method() {
            "pacman" => self.pacman_has(entry),
            "flatpak" => self.flatpak_has(entry),
            "pnpm" => self.pnpm_has(entry),
            "uv" => self.uv_has(entry),
            "archive" => archives::installed(entry, self.files, self.architecture),
            _ => Ok(false),
        }
    }
}

#[cfg(test)]
pub(crate) mod testing {
    use crate::catalog::Entry;
    use crate::env::Vars;
    use std::ffi::OsString;
    use std::os::unix::fs::PermissionsExt;
    use std::path::Path;

    /// An entry from JSON fields.
    pub fn entry(fields: serde_json::Value) -> Entry {
        Entry::from_raw(fields.as_object().unwrap().clone())
    }

    /// Command variables whose `PATH` is only `bin`.
    pub fn path(bin: &Path) -> Vars {
        [(OsString::from("PATH"), bin.as_os_str().to_owned())]
            .into_iter()
            .collect()
    }

    /// An executable named `name` in `bin`, so `which` finds it; the
    /// recording runner answers instead of it.
    pub fn tool(bin: &Path, name: &str) {
        let path = bin.join(name);
        std::fs::write(&path, "#!/bin/sh\nexit 99\n").unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
}
