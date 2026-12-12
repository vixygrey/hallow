//! The machine a rite runs on (#117): home, environment variables, effective
//! UID, os-release, platform, and architecture, captured once so that tests can
//! build any machine from fixtures instead of patching globals.
//!
//! Also ports how `Setup` finds executables: an augmented `PATH` searched with
//! `shutil.which`'s exact rules.

use crate::pyfmt;
use std::collections::BTreeMap;
use std::ffi::{OsStr, OsString};
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::path::{Path, PathBuf};

/// Environment variables, by name.
pub type Vars = BTreeMap<OsString, OsString>;

/// Facts about the machine, read once.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Env {
    /// The home directory (`Path.home()`), not yet resolved.
    pub home: PathBuf,
    /// The working directory (`os.getcwd()`), which relative paths resolve against.
    pub cwd: PathBuf,
    /// The process environment (`os.environ`).
    pub vars: Vars,
    /// The effective user ID (`os.geteuid()`).
    pub euid: u32,
    /// `/etc/os-release`, or why it couldn't be read.
    pub os_release: Result<String, String>,
    /// Whether `/usr/bin/ryoku` is a file.
    pub ryoku_installed: bool,
    /// Python's `sys.platform`: `linux`, `darwin`, ...
    pub platform: String,
    /// Python's `platform.machine()`: the kernel's machine name.
    pub machine: String,
}

impl Env {
    /// The real machine this process runs on.
    pub fn from_process() -> Self {
        let platform = match std::env::consts::OS {
            "macos" => "darwin",
            other => other,
        };
        Env {
            home: std::env::home_dir().unwrap_or_default(),
            cwd: std::env::current_dir().unwrap_or_default(),
            vars: std::env::vars_os().collect(),
            euid: rustix::process::geteuid().as_raw(),
            os_release: std::fs::read_to_string("/etc/os-release")
                .map_err(|error| error.to_string()),
            ryoku_installed: Path::new("/usr/bin/ryoku").is_file(),
            platform: platform.to_string(),
            machine: rustix::system::uname()
                .machine()
                .to_string_lossy()
                .into_owned(),
        }
    }

    /// An environment variable, if set and valid UTF-8.
    pub fn var(&self, name: &str) -> Option<&str> {
        self.vars
            .get(OsStr::new(name))
            .and_then(|value| value.to_str())
    }

    /// The architecture Hallow picks artifacts for (`machine_arch()`).
    pub fn architecture(&self) -> &str {
        match self.machine.as_str() {
            "AMD64" => "x86_64",
            "arm64" => "aarch64",
            other => other,
        }
    }

    /// Whether this is Ryoku on CachyOS (`ryoku_cachyos()`): Linux, an
    /// os-release `ID` of `cachyos`, and `/usr/bin/ryoku` present.
    pub fn ryoku_cachyos(&self) -> Result<bool, String> {
        if self.platform != "linux" {
            return Ok(false);
        }
        let release = self.os_release.as_ref().map_err(Clone::clone)?;
        let mut fields = BTreeMap::new();
        for line in pyfmt::splitlines(release) {
            if let Some((key, value)) = line.split_once('=')
                && !line.starts_with('#')
            {
                fields.insert(key, value.trim_matches(['"', '\'']));
            }
        }
        if fields.get("ID").copied().unwrap_or("").to_lowercase() != "cachyos" {
            return Ok(false);
        }
        Ok(self.ryoku_installed)
    }

    /// The environment Hallow runs commands with (`Setup.env`): `PATH` led by
    /// `~/.local/bin` and the managed pnpm bin, plus `UV_TOOL_BIN_DIR` and
    /// `PNPM_HOME`. `home` is the resolved home directory.
    pub fn command_vars(&self, home: &Path) -> Vars {
        let home = home.as_os_str().as_bytes();
        let join = |suffix: &str| [home, suffix.as_bytes()].concat();
        let mut path = join("/.local/bin:");
        path.extend(join("/.local/share/hallow/pnpm/bin:"));
        path.extend(
            self.vars
                .get(OsStr::new("PATH"))
                .map(|value| value.as_bytes().to_vec())
                .unwrap_or_default(),
        );
        let mut vars = self.vars.clone();
        vars.insert("PATH".into(), OsString::from_vec(path));
        vars.insert(
            "UV_TOOL_BIN_DIR".into(),
            OsString::from_vec(join("/.local/bin")),
        );
        vars.insert(
            "PNPM_HOME".into(),
            OsString::from_vec(join("/.local/share/hallow/pnpm")),
        );
        vars
    }
}

/// `Path(path).resolve()` (non-strict `os.path.realpath`): an absolute path
/// with every existing symlink followed, `..` applied after the links before
/// it, and any missing remainder kept as written. A symlink loop stops
/// resolving at the loop, as `realpath` does; `Path.resolve()` would raise
/// instead, an uncaught crash in Python.
pub fn resolve(path: &Path, cwd: &Path) -> PathBuf {
    fn walk(
        mut resolved: PathBuf,
        rest: &[u8],
        seen: &mut BTreeMap<PathBuf, Option<PathBuf>>,
    ) -> (PathBuf, bool) {
        let rest = match rest.strip_prefix(b"/") {
            Some(stripped) => {
                resolved = PathBuf::from("/");
                stripped
            }
            None => rest,
        };
        let mut parts = rest.split(|byte| *byte == b'/').peekable();
        while let Some(name) = parts.next() {
            match name {
                b"" | b"." => continue,
                b".." => {
                    resolved.pop();
                    continue;
                }
                _ => {}
            }
            let next = resolved.join(OsStr::from_bytes(name));
            let link = std::fs::symlink_metadata(&next)
                .map(|metadata| metadata.file_type().is_symlink())
                .unwrap_or(false);
            if !link {
                resolved = next;
                continue;
            }
            let remainder = || {
                let tail: Vec<&[u8]> = parts.clone().collect();
                tail.join(&b'/')
            };
            match seen.get(&next) {
                Some(Some(target)) => {
                    resolved = target.clone();
                    continue;
                }
                Some(None) => {
                    return (next.join(OsStr::from_bytes(&remainder())), false);
                }
                None => {}
            }
            seen.insert(next.clone(), None);
            let Ok(target) = std::fs::read_link(&next) else {
                resolved = next;
                continue;
            };
            let (target, ok) = walk(resolved, target.as_os_str().as_bytes(), seen);
            if !ok {
                return (target.join(OsStr::from_bytes(&remainder())), false);
            }
            seen.insert(next, Some(target.clone()));
            resolved = target;
        }
        (resolved, true)
    }
    let absolute = cwd.join(path);
    walk(
        PathBuf::from("/"),
        absolute.as_os_str().as_bytes(),
        &mut BTreeMap::new(),
    )
    .0
}

/// `os.path.join(directory, name)` for one PATH entry: an empty entry leaves
/// the name relative, as Python does.
fn join_entry(directory: &[u8], name: &[u8]) -> PathBuf {
    let joined = if directory.is_empty() {
        name.to_vec()
    } else if directory.ends_with(b"/") {
        [directory, name].concat()
    } else {
        [directory, b"/", name].concat()
    };
    PathBuf::from(OsString::from_vec(joined))
}

/// `os.path.exists(path) and os.access(path, X_OK) and not os.path.isdir(path)`.
fn executable(path: &Path) -> bool {
    path.exists() && rustix::fs::access(path, rustix::fs::Access::EXEC_OK).is_ok() && !path.is_dir()
}

/// `shutil.which(name, path=path)` on POSIX: a name with a slash is checked as
/// given; otherwise each `PATH` entry is tried in order, once each. An empty
/// entry means the current directory, and the result is then relative, exactly
/// as Python returns it. An empty `PATH` finds nothing.
pub fn which(name: &str, path: &OsStr) -> Option<PathBuf> {
    if name.contains('/') {
        let candidate = PathBuf::from(name);
        return executable(&candidate).then_some(candidate);
    }
    if path.is_empty() {
        return None;
    }
    let mut seen = std::collections::HashSet::new();
    for directory in path.as_bytes().split(|byte| *byte == b':') {
        if seen.insert(directory) {
            let candidate = join_entry(directory, name.as_bytes());
            if executable(&candidate) {
                return Some(candidate);
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    fn machine(platform: &str, os_release: &str, ryoku_installed: bool) -> Env {
        Env {
            home: PathBuf::from("/home/vixen"),
            cwd: PathBuf::from("/"),
            vars: Vars::new(),
            euid: 1000,
            os_release: Ok(os_release.to_string()),
            ryoku_installed,
            platform: platform.to_string(),
            machine: "x86_64".to_string(),
        }
    }

    fn tool(directory: &Path, name: &str, mode: u32) -> PathBuf {
        let path = directory.join(name);
        std::fs::write(&path, "#!/bin/sh\n").unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(mode)).unwrap();
        path
    }

    #[test]
    fn ryoku_cachyos_reads_os_release_like_python() {
        let cachyos = "# comment\nNAME=\"CachyOS Linux\"\r\nID='CachyOS'\nBROKEN LINE\n";
        assert_eq!(machine("linux", cachyos, true).ryoku_cachyos(), Ok(true));
        assert_eq!(machine("linux", cachyos, false).ryoku_cachyos(), Ok(false));
        assert_eq!(
            machine("linux", "ID=arch\n", true).ryoku_cachyos(),
            Ok(false)
        );
        assert_eq!(machine("darwin", cachyos, true).ryoku_cachyos(), Ok(false));
        // A later ID wins, as in Python's dict.
        assert_eq!(
            machine("linux", "ID=arch\nID=cachyos\n", true).ryoku_cachyos(),
            Ok(true)
        );
        let mut unreadable = machine("linux", "", true);
        unreadable.os_release = Err("no os-release".to_string());
        assert_eq!(unreadable.ryoku_cachyos(), Err("no os-release".to_string()));
    }

    #[test]
    fn architectures_map_like_machine_arch() {
        let mut env = machine("linux", "", false);
        for (raw, expected) in [
            ("x86_64", "x86_64"),
            ("AMD64", "x86_64"),
            ("arm64", "aarch64"),
            ("aarch64", "aarch64"),
            ("riscv64", "riscv64"),
        ] {
            env.machine = raw.to_string();
            assert_eq!(env.architecture(), expected);
        }
    }

    #[test]
    fn command_vars_lead_path_with_hallows_bins() {
        let mut env = machine("linux", "", false);
        env.vars.insert("PATH".into(), "/usr/bin:/bin".into());
        env.vars.insert("KEEP".into(), "me".into());
        let vars = env.command_vars(Path::new("/home/vixen"));
        assert_eq!(
            vars[OsStr::new("PATH")],
            "/home/vixen/.local/bin:/home/vixen/.local/share/hallow/pnpm/bin:/usr/bin:/bin"
        );
        assert_eq!(
            vars[OsStr::new("UV_TOOL_BIN_DIR")],
            "/home/vixen/.local/bin"
        );
        assert_eq!(
            vars[OsStr::new("PNPM_HOME")],
            "/home/vixen/.local/share/hallow/pnpm"
        );
        assert_eq!(vars[OsStr::new("KEEP")], "me");
        // Without a PATH, Python still joins an empty last entry.
        let bare = machine("linux", "", false).command_vars(Path::new("/h"));
        assert_eq!(
            bare[OsStr::new("PATH")],
            "/h/.local/bin:/h/.local/share/hallow/pnpm/bin:"
        );
    }

    #[test]
    fn which_follows_shutil_which() {
        let first = tempfile::tempdir().unwrap();
        let second = tempfile::tempdir().unwrap();
        let earlier = tool(second.path(), "tool", 0o755);
        tool(first.path(), "tool", 0o755);
        tool(first.path(), "plain", 0o644);
        std::fs::create_dir(first.path().join("folder")).unwrap();
        let path = OsString::from(format!(
            "{}:{}",
            second.path().display(),
            first.path().display()
        ));
        assert_eq!(which("tool", &path), Some(earlier.clone()));
        assert_eq!(which("plain", &path), None, "not executable");
        assert_eq!(which("folder", &path), None, "a directory");
        assert_eq!(which("tool", OsStr::new("")), None, "empty PATH");
        let named = earlier.to_str().unwrap();
        assert_eq!(
            which(named, OsStr::new("")),
            Some(earlier.clone()),
            "a path is checked as given"
        );
    }

    #[test]
    fn empty_and_relative_entries_join_like_os_path_join() {
        assert_eq!(join_entry(b"", b"tool"), Path::new("tool"));
        assert_eq!(join_entry(b".", b"tool"), Path::new("./tool"));
        assert_eq!(join_entry(b"/bin/", b"tool"), Path::new("/bin/tool"));
        assert_eq!(join_entry(b"/bin", b"tool"), Path::new("/bin/tool"));
    }

    #[test]
    fn resolve_follows_path_resolve() {
        let root = tempfile::tempdir().unwrap();
        let root = root.path().canonicalize().unwrap();
        let real = root.join("real");
        std::fs::create_dir_all(real.join("share")).unwrap();
        std::os::unix::fs::symlink(&real, root.join("link")).unwrap();
        std::os::unix::fs::symlink("real/share", root.join("relative")).unwrap();
        std::os::unix::fs::symlink("loop", root.join("loop")).unwrap();
        let cases = [
            ("link/share", "real/share"),
            ("link/share/missing/../x", "real/share/x"),
            ("link/../other", "other"),
            ("relative/./a//b/", "real/share/a/b"),
            ("missing/../link", "real"),
            ("loop/after", "loop/after"),
        ];
        for (path, expected) in cases {
            assert_eq!(
                resolve(Path::new(path), &root),
                root.join(expected),
                "{path}"
            );
            let absolute = root.join(path);
            assert_eq!(
                resolve(&absolute, Path::new("/elsewhere")),
                root.join(expected)
            );
        }
        assert_eq!(resolve(Path::new("/../.."), &root), Path::new("/"));
    }

    #[test]
    fn the_real_process_is_described() {
        let env = Env::from_process();
        assert!(["linux", "darwin"].contains(&env.platform.as_str()));
        assert!(!env.machine.is_empty());
        assert!(env.home.is_absolute());
    }
}
