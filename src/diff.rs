//! `--scry` (#124): unified diffs between the home files Hallow manages and
//! what it would deploy, for exactly the paths asked for. Nothing is written,
//! and nothing is printed unless every requested diff succeeds, so a late
//! refusal never discloses an earlier file.

use crate::difflib;
use crate::env::{self, Env};
use crate::files::{self, Error, Files, Result};
use crate::pyfmt;
use crate::theme;
use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::io;
use std::path::Path;

/// The largest file `--scry` reads (`DIFF_FILE_LIMIT`).
pub const FILE_LIMIT: u64 = 64 * 1024;

/// The most `--scry` prints (`DIFF_OUTPUT_LIMIT`).
pub const OUTPUT_LIMIT: usize = 256 * 1024;

fn refuse<T>(message: impl Into<String>) -> Result<T> {
    Err(Error::Safety(message.into()))
}

/// `safe_diff_name`: printable ASCII, and exactly the home-relative path it
/// names, so nothing is normalized behind the user's back.
fn safe_name(name: &str) -> Result<&str> {
    if !name.bytes().all(|byte| (32..=126).contains(&byte)) {
        return refuse("Unsafe --diff path (non-printable or non-ASCII character)");
    }
    if files::relative_path(name)?.to_str() != Some(name) {
        return refuse("Unsafe --diff path (use an exact home-relative path)");
    }
    Ok(name)
}

/// `diff_text`: UTF-8 with no control or other non-printable characters
/// besides newlines.
fn text<'a>(data: &'a [u8], name: &str) -> Result<&'a str> {
    let Ok(text) = std::str::from_utf8(data) else {
        return refuse(format!("Unsuitable non-UTF-8 content: {name}"));
    };
    if text.chars().any(|c| c != '\n' && !pyfmt::isprintable(c)) {
        return refuse(format!(
            "Unsuitable binary or control-character content: {name}"
        ));
    }
    Ok(text)
}

/// The Python exception an OS error becomes, as its type name.
fn python_error_name(error: &io::Error) -> &'static str {
    use rustix::io::Errno;
    let Some(code) = error.raw_os_error() else {
        return "OSError";
    };
    let errno = Errno::from_raw_os_error(code);
    match errno {
        _ if errno == Errno::NOENT => "FileNotFoundError",
        _ if errno == Errno::ACCESS || errno == Errno::PERM => "PermissionError",
        _ if errno == Errno::NOTDIR => "NotADirectoryError",
        _ if errno == Errno::ISDIR => "IsADirectoryError",
        _ if errno == Errno::EXIST => "FileExistsError",
        _ if errno == Errno::INTR => "InterruptedError",
        _ if errno == Errno::TIMEDOUT => "TimeoutError",
        _ => "OSError",
    }
}

/// The current bytes at `name`, `None` if nothing is there.
fn current(files: &Files, name: &str) -> Result<Option<Vec<u8>>> {
    let target = files.target(name)?;
    match std::fs::symlink_metadata(&target) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error.into()),
        Ok(_) => Ok(Some(Files::read_bounded(&target, FILE_LIMIT)?)),
    }
}

/// Output that refuses to grow past [`OUTPUT_LIMIT`] bytes.
#[derive(Default)]
struct Output {
    text: String,
}

impl Output {
    fn append(&mut self, text: &str) -> Result<()> {
        if self.text.len() + text.len() > OUTPUT_LIMIT {
            return refuse(format!("Diff output exceeds {OUTPUT_LIMIT} bytes"));
        }
        self.text.push_str(text);
        Ok(())
    }
}

/// `Setup.diff`: the scrying text for the requested paths, each once, in
/// the order first asked. Every path must be a dotfile Hallow deploys (none
/// with `--apps-only`), and XDG directories must be standard.
pub fn scry(requested: &[String], files: &Files, env: &Env, apps_only: bool) -> Result<String> {
    let mut names: Vec<&str> = Vec::new();
    for name in requested {
        let name = safe_name(name)?;
        if !names.contains(&name) {
            names.push(name);
        }
    }
    for (variable, suffix) in [
        ("XDG_CONFIG_HOME", ".config"),
        ("XDG_DATA_HOME", ".local/share"),
    ] {
        let Some(value) = env.vars.get(OsStr::new(variable)) else {
            continue;
        };
        if !value.is_empty()
            && env::resolve(Path::new(value), &env.cwd)
                != env::resolve(&files.home().join(suffix), &env.cwd)
        {
            return refuse(format!(
                "{variable} is nonstandard; refusing configuration diffs"
            ));
        }
    }
    let inventory: BTreeMap<String, &[u8]> = if apps_only {
        BTreeMap::new()
    } else {
        theme::dotfiles().collect()
    };
    for name in &names {
        if !inventory.contains_key(*name) {
            return refuse(format!("Unmanaged or unselected --diff path: {name}"));
        }
    }
    let mut output = Output::default();
    output.append(
        "Scrying only, nothing changes; replacement requires a separate --apply (--bind) with exact --replace.\n",
    )?;
    for name in names {
        let desired = inventory[name];
        let read = || -> Result<Option<Vec<u8>>> {
            if desired.len() as u64 > FILE_LIMIT {
                return refuse(format!("Desired file exceeds {FILE_LIMIT} bytes"));
            }
            current(files, name)
        };
        let current = read().or_else(|error| {
            let kind = match &error {
                Error::Safety(_) => "SafetyError",
                Error::Io(error) => python_error_name(error),
                Error::Interrupted => return Err(Error::Interrupted),
            };
            refuse(format!(
                "Protected or unsuitable --diff path: {name} ({kind})"
            ))
        })?;
        let desired_text = text(desired, name)?;
        let current_text = match &current {
            Some(data) => text(data, name)?,
            None => "",
        };
        if current.as_deref() == Some(desired) {
            output.append(&format!("UNCHANGED {name}\n"))?;
            continue;
        }
        let label = if current.is_none() {
            "MISSING (new)"
        } else {
            "DIFF"
        };
        output.append(&format!("{label} {name}\n"))?;
        let before: Vec<&str> = current_text.split_inclusive('\n').collect();
        let after: Vec<&str> = desired_text.split_inclusive('\n').collect();
        let from = format!("current/{name}");
        let to = format!("desired/{name}");
        for line in difflib::unified_diff(&before, &after, &from, &to) {
            output.append(&line)?;
            if !line.ends_with('\n') {
                output.append("\n\\ No newline at end of file\n")?;
            }
        }
    }
    Ok(output.text)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::env::Vars;
    use std::ffi::OsString;
    use std::os::unix::fs::PermissionsExt;
    use std::path::PathBuf;

    const KITTY: &str = ".config/ryoku/user_edits/kitty/kitty.conf";

    struct Home {
        _root: tempfile::TempDir,
        path: PathBuf,
        env: Env,
    }

    impl Home {
        fn new() -> Self {
            let root = tempfile::tempdir().unwrap();
            let path = root.path().canonicalize().unwrap();
            let env = Env {
                home: path.clone(),
                cwd: path.clone(),
                vars: Vars::new(),
                euid: 1000,
                os_release: Ok(String::new()),
                ryoku_installed: false,
                platform: "linux".to_string(),
                machine: "x86_64".to_string(),
            };
            Home {
                _root: root,
                path,
                env,
            }
        }

        fn write(&self, name: &str, data: &[u8]) -> PathBuf {
            let path = self.path.join(name);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(&path, data).unwrap();
            path
        }

        fn scry(&self, names: &[&str]) -> Result<String> {
            let files = Files::new(&self.path, Vec::<String>::new()).unwrap();
            let names: Vec<String> = names.iter().map(|name| name.to_string()).collect();
            scry(&names, &files, &self.env, false)
        }

        /// Every path under home with its bytes, to show nothing changed.
        fn snapshot(&self) -> Vec<(PathBuf, Option<Vec<u8>>)> {
            let mut entries = Vec::new();
            let mut stack = vec![self.path.clone()];
            while let Some(directory) = stack.pop() {
                for entry in std::fs::read_dir(directory).unwrap() {
                    let path = entry.unwrap().path();
                    let metadata = std::fs::symlink_metadata(&path).unwrap();
                    if metadata.is_dir() {
                        stack.push(path.clone());
                    }
                    let data = metadata.is_file().then(|| std::fs::read(&path).unwrap());
                    entries.push((path, data));
                }
            }
            entries.sort();
            entries
        }
    }

    fn desired(name: &str) -> &'static [u8] {
        theme::dotfiles()
            .find(|(destination, _)| destination == name)
            .unwrap()
            .1
    }

    // Ported from tests/test_config_diff.py.
    #[test]
    fn diffs_show_changes_unchanged_and_missing_files_once() {
        let home = Home::new();
        let original = home.write(KITTY, b"private local setting\n");
        let before = home.snapshot();
        let out = home.scry(&[KITTY, KITTY]).unwrap();
        assert_eq!(out.matches(&format!("--- current/{KITTY}")).count(), 1);
        assert!(out.contains(&format!("+++ desired/{KITTY}")));
        assert!(out.contains("\n-private local setting\n"));
        assert!(out.starts_with("Scrying only, nothing changes; replacement requires a separate --apply (--bind) with exact --replace.\n"));
        assert_eq!(home.snapshot(), before, "nothing written");
        std::fs::write(&original, desired(KITTY)).unwrap();
        let out = home.scry(&[KITTY]).unwrap();
        assert!(out.ends_with(&format!("\nUNCHANGED {KITTY}\n")));
        assert!(!out.contains("--- current/"));
        std::fs::remove_file(&original).unwrap();
        assert!(
            home.scry(&[KITTY])
                .unwrap()
                .contains(&format!("\nMISSING (new) {KITTY}\n"))
        );
        assert!(!original.exists());
    }

    #[test]
    fn a_missing_final_newline_is_marked() {
        let home = Home::new();
        home.write(KITTY, b"private local setting");
        let out = home.scry(&[KITTY]).unwrap();
        assert!(
            out.contains("-private local setting\n\\ No newline at end of file\n+"),
            "{out}"
        );
    }

    fn protected(home: &Home, kind: &str) {
        let error = home.scry(&[KITTY]).unwrap_err().to_string();
        assert_eq!(
            error,
            format!("Protected or unsuitable --diff path: {KITTY} ({kind})")
        );
    }

    #[test]
    fn symlinks_ancestors_and_special_files_are_protected() {
        let home = Home::new();
        let marker = home.write("personal", b"never follow\n");
        let target = home.path.join(KITTY);
        std::fs::create_dir_all(target.parent().unwrap()).unwrap();
        std::os::unix::fs::symlink(&marker, &target).unwrap();
        protected(&home, "SafetyError");
        std::fs::remove_file(&target).unwrap();
        let config = home.path.join(".config");
        std::fs::rename(&config, home.path.join("config-backup")).unwrap();
        std::os::unix::fs::symlink(home.path.join("config-backup"), &config).unwrap();
        protected(&home, "SafetyError");
        std::fs::remove_file(&config).unwrap();
        std::fs::rename(home.path.join("config-backup"), &config).unwrap();
        let status = std::process::Command::new("mkfifo")
            .arg(&target)
            .status()
            .unwrap();
        assert!(status.success());
        protected(&home, "SafetyError");
        std::fs::remove_file(&target).unwrap();
        std::fs::create_dir(&target).unwrap();
        protected(&home, "SafetyError");
        assert_eq!(std::fs::read(&marker).unwrap(), b"never follow\n");
    }

    #[test]
    fn unreadable_files_name_pythons_error() {
        if rustix::process::geteuid().is_root() {
            return;
        }
        let home = Home::new();
        let path = home.write(KITTY, b"secret\n");
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o000)).unwrap();
        protected(&home, "PermissionError");
    }

    #[test]
    fn unsuitable_text_and_oversized_files_are_refused() {
        let home = Home::new();
        for (data, message) in [
            (
                &b"\x00binary"[..],
                "Unsuitable binary or control-character content",
            ),
            (b"\xffinvalid", "Unsuitable non-UTF-8 content"),
            (
                b"escape\x1b[31m",
                "Unsuitable binary or control-character content",
            ),
            (
                b"return\rline",
                "Unsuitable binary or control-character content",
            ),
            (
                b"tab\tline",
                "Unsuitable binary or control-character content",
            ),
        ] {
            home.write(KITTY, data);
            assert_eq!(
                home.scry(&[KITTY]).unwrap_err().to_string(),
                format!("{message}: {KITTY}")
            );
        }
        home.write(KITTY, &vec![b'x'; FILE_LIMIT as usize + 1]);
        protected(&home, "SafetyError");
    }

    #[test]
    fn a_late_refusal_discloses_nothing() {
        let home = Home::new();
        home.write(KITTY, b"PRIVATE_MARKER_DO_NOT_PRINT\n");
        home.write(".config/btop/btop.conf", b"\x00bad");
        let error = home.scry(&[KITTY, ".config/btop/btop.conf"]).unwrap_err();
        assert!(!error.to_string().contains("PRIVATE_MARKER"));
    }

    #[test]
    fn output_is_capped() {
        let mut output = Output::default();
        output.append(&"x".repeat(OUTPUT_LIMIT)).unwrap();
        let error = output.append("y").unwrap_err().to_string();
        assert_eq!(error, format!("Diff output exceeds {OUTPUT_LIMIT} bytes"));
    }

    #[test]
    fn nonstandard_xdg_is_refused() {
        let mut home = Home::new();
        home.write(KITTY, b"PRIVATE_MARKER_DO_NOT_PRINT\n");
        for variable in ["XDG_CONFIG_HOME", "XDG_DATA_HOME"] {
            home.env.vars = [(
                OsString::from(variable),
                home.path.join("other").into_os_string(),
            )]
            .into_iter()
            .collect();
            assert_eq!(
                home.scry(&[KITTY]).unwrap_err().to_string(),
                format!("{variable} is nonstandard; refusing configuration diffs")
            );
        }
        home.env.vars = [(
            OsString::from("XDG_CONFIG_HOME"),
            home.path.join(".config").into_os_string(),
        )]
        .into_iter()
        .collect();
        assert!(home.scry(&[KITTY]).is_ok(), "the standard location is fine");
    }

    #[test]
    fn apps_only_manages_no_files() {
        let home = Home::new();
        let files = Files::new(&home.path, Vec::<String>::new()).unwrap();
        let error = scry(&[".zshrc".to_string()], &files, &home.env, true).unwrap_err();
        assert_eq!(
            error.to_string(),
            "Unmanaged or unselected --diff path: .zshrc"
        );
    }
}
