//! flatpak: app metadata under the user and system installations, and the
//! user's remotes from `repo/config`, read without running the flatpak CLI
//! (which can write to home).
//!
//! `repo/config` is a GLib keyfile that Python reads with `configparser`. The
//! parser here follows `ConfigParser(interpolation=None)` exactly: the same
//! sections, values, and continuation lines, the same errors, and the same
//! messages, so a config Python refused is refused alike.

use super::Detector;
use crate::catalog::Entry;
use crate::files::{Error, Files, Result};
use crate::pyfmt::{self, isspace};
use std::collections::{BTreeMap, HashSet};
use std::ffi::OsStr;
use std::path::PathBuf;

/// The system-wide flatpak installation.
pub const SYSTEM_DATA: &str = "/var/lib/flatpak";

/// The largest `repo/config` read (`DIFF_FILE_LIMIT`).
const CONFIG_LIMIT: u64 = 64 * 1024;

impl Detector<'_> {
    /// `Setup.flatpak_data`: the user installation, under `XDG_DATA_HOME` when
    /// it is set and not empty.
    pub fn flatpak_data(&self) -> PathBuf {
        let base = match self.vars.get(OsStr::new("XDG_DATA_HOME")) {
            Some(value) if !value.is_empty() => PathBuf::from(value),
            _ => self.files.home().join(".local/share"),
        };
        base.join("flatpak")
    }

    /// `Setup.flatpak_remotes`: each user remote's URL, by name. No config
    /// means no remotes; an unreadable or malformed one stops.
    pub fn flatpak_remotes(&self) -> Result<BTreeMap<String, String>> {
        let config = self.flatpak_data().join("repo/config");
        if !config.exists() {
            return Ok(BTreeMap::new());
        }
        let read = || -> std::result::Result<_, String> {
            let data = Files::read_bounded(&config, CONFIG_LIMIT).map_err(|e| e.to_string())?;
            remotes(pyfmt::decode_utf8(&data)?)
        };
        read()
            .map_err(|error| Error::Safety(format!("Cannot inspect user Flatpak remotes: {error}")))
    }

    /// A flatpak entry is installed when flatpak is present and the app's
    /// metadata exists in the user or system installation.
    pub(super) fn flatpak_has(&self, entry: &Entry) -> Result<bool> {
        if self.executable("flatpak").is_none() {
            return Ok(false);
        }
        Ok([self.flatpak_data(), self.system_flatpak.clone()]
            .iter()
            .any(|root| {
                root.join("app")
                    .join(entry.package())
                    .join("current/active/metadata")
                    .is_file()
            }))
    }
}

/// The `url` of every `[remote "<name>"]` section, falling back to
/// `[DEFAULT]` and then to `""`, as `parser.get(..., fallback="")` reads it.
pub fn remotes(text: &str) -> std::result::Result<BTreeMap<String, String>, String> {
    let keyfile = Keyfile::parse(text)?;
    Ok(keyfile
        .sections
        .iter()
        .filter(|(name, _)| name.starts_with("remote \"") && name.ends_with('"'))
        .map(|(name, options)| {
            // name[8:-1]: `remote "` alone leaves an empty name.
            let remote = name.get(8..name.len() - 1).unwrap_or("").to_string();
            let url = options
                .get("url")
                .or_else(|| keyfile.defaults.get("url"))
                .cloned()
                .unwrap_or_default();
            (remote, url)
        })
        .collect())
}

/// Options by name, each value its lines until joined.
type Options = BTreeMap<String, Vec<String>>;

/// A parsed keyfile: named sections in file order, and `[DEFAULT]`.
#[derive(Default)]
struct Keyfile {
    sections: Vec<(String, BTreeMap<String, String>)>,
    defaults: BTreeMap<String, String>,
}

/// Which section option lines go to.
#[derive(Clone, Copy)]
enum Current {
    Default,
    Section(usize),
}

impl Current {
    fn options<'a>(
        self,
        sections: &'a mut [(String, Options)],
        defaults: &'a mut Options,
    ) -> &'a mut Options {
        match self {
            Current::Default => defaults,
            Current::Section(index) => &mut sections[index].1,
        }
    }
}

const SOURCE: &str = "'<string>'";

impl Keyfile {
    /// `RawConfigParser._read` with the default options: `=` and `:`
    /// delimiters, `#` and `;` full-line comments, no inline comments, empty
    /// lines kept in values, strict duplicates, and lowercased option names.
    fn parse(text: &str) -> std::result::Result<Self, String> {
        let mut sections: Vec<(String, Options)> = Vec::new();
        let mut defaults = Options::new();
        let mut added: HashSet<(String, Option<String>)> = HashSet::new();
        let mut current: Option<Current> = None;
        let mut section_name = String::new();
        let mut option: Option<String> = None;
        let mut indent_level = 0;
        let mut bad_lines = Vec::new();
        for (index, line) in text.split_inclusive('\n').enumerate() {
            let number = index + 1;
            let comment = pyfmt::strip(line).starts_with(['#', ';']);
            let value = if comment { "" } else { pyfmt::strip(line) };
            let named = option.as_deref().filter(|name| !name.is_empty());
            if value.is_empty() {
                if !comment && let (Some(current), Some(name)) = (current, named) {
                    let lines = current.options(&mut sections, &mut defaults);
                    lines
                        .get_mut(name)
                        .expect("set when named")
                        .push(String::new());
                }
                continue;
            }
            let indent = line.chars().position(|c| !isspace(c)).unwrap_or(0);
            if let (Some(current), Some(name)) = (current, named)
                && indent > indent_level
            {
                let lines = current.options(&mut sections, &mut defaults);
                lines
                    .get_mut(name)
                    .expect("set when named")
                    .push(value.to_string());
                continue;
            }
            indent_level = indent;
            if let Some(header) = header(value) {
                if sections.iter().any(|(name, _)| name == header) {
                    return Err(format!(
                        "While reading from {SOURCE} [line {number:2}]: section {} already exists",
                        pyfmt::repr(header)
                    ));
                }
                if header == "DEFAULT" {
                    current = Some(Current::Default);
                } else {
                    sections.push((header.to_string(), Options::new()));
                    added.insert((header.to_string(), None));
                    current = Some(Current::Section(sections.len() - 1));
                }
                section_name = header.to_string();
                option = None;
                continue;
            }
            let Some(current) = current else {
                return Err(format!(
                    "File contains no section headers.\nfile: {SOURCE}, line: {number}\n{}",
                    pyfmt::repr(line)
                ));
            };
            let Some(delimiter) = value.find(['=', ':']) else {
                bad_lines.push((number, line));
                continue;
            };
            let raw_name = value[..delimiter].trim_end_matches(isspace);
            if raw_name.is_empty() {
                bad_lines.push((number, line));
            }
            let name = raw_name.to_lowercase();
            if !added.insert((section_name.clone(), Some(name.clone()))) {
                return Err(format!(
                    "While reading from {SOURCE} [line {number:2}]: option {} in section {} already exists",
                    pyfmt::repr(&name),
                    pyfmt::repr(&section_name)
                ));
            }
            let lines = current.options(&mut sections, &mut defaults);
            lines.insert(
                name.clone(),
                vec![pyfmt::strip(&value[delimiter + 1..]).to_string()],
            );
            option = Some(name);
        }
        if !bad_lines.is_empty() {
            let mut message = format!("Source contains parsing errors: {SOURCE}");
            for (number, line) in bad_lines {
                message.push_str(&format!("\n\t[line {number:2}]: {}", pyfmt::repr(line)));
            }
            return Err(message);
        }
        let join = |options: Options| -> BTreeMap<String, String> {
            options
                .into_iter()
                .map(|(name, lines)| (name, pyfmt::rstrip(&lines.join("\n")).to_string()))
                .collect()
        };
        Ok(Keyfile {
            sections: sections
                .into_iter()
                .map(|(name, options)| (name, join(options)))
                .collect(),
            defaults: join(defaults),
        })
    }
}

/// `SECTCRE.match`: `[`, then the longest non-empty run up to a later `]`.
fn header(value: &str) -> Option<&str> {
    let rest = value.strip_prefix('[')?;
    let end = rest.rfind(']')?;
    (end > 0).then(|| &rest[..end])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::files::Files;
    use crate::managers::testing::{entry, path, tool};
    use crate::runner::RecordingRunner;
    use serde_json::json;

    #[test]
    fn headers_match_like_sectcre() {
        assert_eq!(header("[a]"), Some("a"));
        assert_eq!(header("[a] x ] y"), Some("a] x "));
        assert_eq!(header("[]"), None);
        assert_eq!(header("[]]"), Some("]"));
        assert_eq!(header("[a"), None);
        assert_eq!(header("a]"), None);
    }

    // Ported from tests/test_safety.py: detection reads metadata, never the CLI.
    #[test]
    fn apps_are_found_in_user_or_system_metadata() {
        let root = tempfile::tempdir().unwrap();
        let home = root.path().join("home");
        let bin = root.path().join("bin");
        let system = root.path().join("system");
        for directory in [&home, &bin, &system] {
            std::fs::create_dir_all(directory).unwrap();
        }
        let files = Files::new(&home, Vec::<String>::new()).unwrap();
        let mut vars = path(&bin);
        let mut runner = RecordingRunner::new();
        let bitwarden = entry(
            json!({"id": "bitwarden", "method": "flatpak", "package": "com.bitwarden.desktop"}),
        );
        let metadata = |root: &std::path::Path| {
            let path = root.join("app/com.bitwarden.desktop/current/active/metadata");
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(&path, "[Application]\nname=com.bitwarden.desktop\n").unwrap();
        };
        {
            let mut detector = Detector::new(&files, &vars, &mut runner, "x86_64");
            detector.system_flatpak = system.clone();
            metadata(&detector.flatpak_data());
            assert!(
                !detector.is_installed(&bitwarden).unwrap(),
                "flatpak missing"
            );
        }
        tool(&bin, "flatpak");
        let custom = root.path().join("data");
        vars.insert("XDG_DATA_HOME".into(), custom.clone().into());
        let mut detector = Detector::new(&files, &vars, &mut runner, "x86_64");
        detector.system_flatpak = system.clone();
        assert_eq!(detector.flatpak_data(), custom.join("flatpak"));
        assert!(
            !detector.is_installed(&bitwarden).unwrap(),
            "only in ~/.local/share"
        );
        metadata(&system);
        assert!(detector.is_installed(&bitwarden).unwrap());
        std::fs::remove_dir_all(&system).unwrap();
        metadata(&custom.join("flatpak"));
        assert!(detector.is_installed(&bitwarden).unwrap());
        drop(detector);
        assert!(runner.calls.is_empty(), "the flatpak CLI never runs");
    }

    #[test]
    fn an_empty_xdg_data_home_means_the_default() {
        let root = tempfile::tempdir().unwrap();
        let files = Files::new(root.path(), Vec::<String>::new()).unwrap();
        let mut vars = path(root.path());
        vars.insert("XDG_DATA_HOME".into(), "".into());
        let mut runner = RecordingRunner::new();
        let detector = Detector::new(&files, &vars, &mut runner, "x86_64");
        assert_eq!(
            detector.flatpak_data(),
            files.home().join(".local/share/flatpak")
        );
        assert!(detector.flatpak_remotes().unwrap().is_empty(), "no config");
    }

    #[test]
    fn a_symlinked_config_is_refused() {
        let root = tempfile::tempdir().unwrap();
        let files = Files::new(root.path(), Vec::<String>::new()).unwrap();
        let vars = path(root.path());
        let mut runner = RecordingRunner::new();
        let detector = Detector::new(&files, &vars, &mut runner, "x86_64");
        let config = detector.flatpak_data().join("repo/config");
        std::fs::create_dir_all(config.parent().unwrap()).unwrap();
        let real = root.path().join("real-config");
        std::fs::write(
            &real,
            "[remote \"flathub\"]\nurl=https://dl.flathub.org/repo/\n",
        )
        .unwrap();
        std::os::unix::fs::symlink(&real, &config).unwrap();
        let error = detector.flatpak_remotes().unwrap_err().to_string();
        assert!(
            error.starts_with("Cannot inspect user Flatpak remotes: "),
            "{error}"
        );
    }
}
