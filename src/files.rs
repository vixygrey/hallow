//! Safe home-file deployment, a line-for-line port of `safe_files.py` (#112).
//!
//! Never follow a symlink and never overwrite a file without explicit consent:
//! an existing file that differs is preserved (an old ward) unless it was named
//! for replacement, and then it is backed up first.

use crate::pyfmt;
use crate::report::paint;
use rustix::fs::OFlags;
use std::cell::RefCell;
use std::collections::BTreeSet;
use std::fmt;
use std::fs::{self, DirBuilder, File, OpenOptions, Permissions};
use std::io::{self, Read, Write};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt};
use std::path::{Component, Path, PathBuf};

/// What Hallow says when Ctrl-C stops a binding.
pub const INTERRUPTED: &str =
    "The rite was interrupted. What was bound stays bound; rerun to reconcile.";

/// Why a file operation stopped.
#[derive(Debug)]
pub enum Error {
    /// A safety rule refused the operation (Python's `SafetyError`).
    Safety(String),
    /// The operating system refused it (Python's `OSError`).
    Io(io::Error),
    /// Ctrl-C stopped a binding (Python's `KeyboardInterrupt`).
    Interrupted,
}

impl fmt::Display for Error {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Safety(message) => formatter.write_str(message),
            Error::Io(error) => error.fmt(formatter),
            Error::Interrupted => formatter.write_str(INTERRUPTED),
        }
    }
}

impl std::error::Error for Error {}

impl From<io::Error> for Error {
    fn from(error: io::Error) -> Self {
        Error::Io(error)
    }
}

impl From<rustix::io::Errno> for Error {
    fn from(error: rustix::io::Errno) -> Self {
        Error::Io(error.into())
    }
}

pub type Result<T> = std::result::Result<T, Error>;

fn safety<T>(message: String) -> Result<T> {
    Err(Error::Safety(message))
}

/// What deploying a file would do, or did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    /// The file doesn't exist and will be written.
    Create,
    /// The file already has these bytes and mode.
    Unchanged,
    /// The file has these bytes but needs its executable mode.
    Mode,
    /// The file differs and was named for replacement: back up, then replace.
    Replace,
    /// The file differs and wasn't named: leave it alone (an old ward).
    Preserve,
    /// The path is a symlink, under one, or not a regular file: never touched.
    Protected,
}

impl Status {
    /// The token Python prints and writes to JSON.
    pub fn as_str(self) -> &'static str {
        match self {
            Status::Create => "create",
            Status::Unchanged => "unchanged",
            Status::Mode => "mode",
            Status::Replace => "replace",
            Status::Preserve => "preserve",
            Status::Protected => "protected",
        }
    }
}

/// A home-relative path: never empty, absolute, `.`, or containing `..`.
/// Normalized like Python's `Path`: repeated slashes and `.` segments drop out.
pub fn relative_path(value: &str) -> Result<PathBuf> {
    let refuse = || safety(format!("Unsafe relative path: {}", pyfmt::repr(value)));
    let mut path = PathBuf::new();
    for component in Path::new(value).components() {
        match component {
            Component::Normal(part) => path.push(part),
            Component::CurDir => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => return refuse(),
        }
    }
    if path.as_os_str().is_empty() {
        return refuse();
    }
    Ok(path)
}

/// The SHA-256 of `data` as lowercase hex (`safe_files.digest`).
pub fn digest(data: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    Sha256::digest(data)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// Writes files under one home directory, safely.
#[derive(Debug)]
pub struct Files {
    home: PathBuf,
    replacements: BTreeSet<String>,
    /// Backups made by replacements, in order. Writing needs only a shared
    /// `Files`, so a binding can deploy while its detector reads.
    backups: RefCell<Vec<PathBuf>>,
    /// `BACKUP` lines not yet printed; see [`Files::take_notices`].
    notices: RefCell<String>,
}

impl Files {
    /// `home` must exist; it is resolved once. `replacements` are the
    /// home-relative paths you approved replacing (`--replace`).
    pub fn new<I, S>(home: &Path, replacements: I) -> Result<Self>
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        let replacements = replacements
            .into_iter()
            .map(|value| Ok(relative_path(value.as_ref())?.display().to_string()))
            .collect::<Result<_>>()?;
        Ok(Files {
            home: home.canonicalize()?,
            replacements,
            backups: RefCell::new(Vec::new()),
            notices: RefCell::new(String::new()),
        })
    }

    /// The resolved home directory.
    pub fn home(&self) -> &Path {
        &self.home
    }

    /// The absolute path for `relative`, refusing it if the path or any parent
    /// below home is a symlink, or any parent is not a directory.
    pub fn target(&self, relative: &str) -> Result<PathBuf> {
        let path = self.home.join(relative_path(relative)?);
        for parent in path.ancestors() {
            if parent == self.home {
                break;
            }
            let Some(metadata) = lstat(parent)? else {
                continue;
            };
            if metadata.file_type().is_symlink() {
                return safety(format!("Refusing symlink: {}", parent.display()));
            }
            if parent != path && !metadata.is_dir() {
                return safety(format!("Not a directory: {}", parent.display()));
            }
        }
        Ok(path)
    }

    /// The `BACKUP <path> -> <backup>` lines written since the last call,
    /// each with its newline. Python prints them from `put`; the binding
    /// prints them at the same point in its output.
    pub fn take_notices(&self) -> String {
        std::mem::take(&mut self.notices.borrow_mut())
    }

    /// Backups made by replacements so far, in order.
    pub fn backups(&self) -> Vec<PathBuf> {
        self.backups.borrow().clone()
    }

    /// What `put` would do with these bytes and mode, without changing anything.
    pub fn status(&self, relative: &str, data: &[u8], mode: u32) -> Result<Status> {
        self.status_with(relative, data, mode, false)
    }

    /// `status`, treating `relative` as approved for replacement if `approved`.
    fn status_with(
        &self,
        relative: &str,
        data: &[u8],
        mode: u32,
        approved: bool,
    ) -> Result<Status> {
        let path = match self.target(relative) {
            Ok(path) => path,
            Err(Error::Safety(_)) => return Ok(Status::Protected),
            Err(error) => return Err(error),
        };
        let Some(metadata) = stat(&path)? else {
            return Ok(Status::Create);
        };
        if !metadata.is_file() {
            return Ok(Status::Protected);
        }
        if Self::read(&path)? == data {
            if mode & 0o111 != 0 && metadata.permissions().mode() & 0o777 != mode {
                return Ok(Status::Mode);
            }
            return Ok(Status::Unchanged);
        }
        // Python compares the raw argument with the normalized approvals.
        if approved || self.replacements.contains(relative) {
            Ok(Status::Replace)
        } else {
            Ok(Status::Preserve)
        }
    }

    /// A regular file's bytes, refusing symlinks and anything else.
    pub fn read(path: &Path) -> Result<Vec<u8>> {
        let mut file = open_read(path, OFlags::NOFOLLOW)?;
        if !file.metadata()?.is_file() {
            return safety(format!("Not a regular file: {}", path.display()));
        }
        let mut data = Vec::new();
        file.read_to_end(&mut data)?;
        Ok(data)
    }

    /// A regular file's bytes, refusing symlinks, never blocking on a special
    /// file, and refusing anything over `limit` bytes.
    pub fn read_bounded(path: &Path, limit: u64) -> Result<Vec<u8>> {
        let file = open_read(path, OFlags::NOFOLLOW | OFlags::NONBLOCK)?;
        let metadata = file.metadata()?;
        if !metadata.is_file() {
            return safety(format!("Not a regular file: {}", path.display()));
        }
        let too_large = || safety(format!("File exceeds {limit} bytes: {}", path.display()));
        if metadata.len() > limit {
            return too_large();
        }
        let mut data = Vec::new();
        file.take(limit + 1).read_to_end(&mut data)?;
        if data.len() as u64 > limit {
            return too_large();
        }
        Ok(data)
    }

    /// Create a home-relative directory (mode 0700) and any missing parents.
    pub fn directory(&self, relative: &str) -> Result<PathBuf> {
        let path = self.target(relative)?;
        make_directory(&path, 0o700)?;
        Ok(path)
    }

    /// Deploy `data` at `relative` with `mode`, if it is safe and allowed.
    ///
    /// New files are written to a same-directory temporary file, synced, then
    /// hard-linked into place, so a file created meanwhile makes the link fail
    /// instead of being overwritten. A replacement is backed up first, and the
    /// destination is re-read to confirm it didn't change before it is replaced.
    pub fn put(&self, relative: &str, data: &[u8], mode: u32) -> Result<Status> {
        self.put_with(relative, data, mode, false)
    }

    /// `put`, approving this one path for replacement, as Python does for a
    /// receipt by adding it to `replacements` around the write. The backup
    /// and the changed-during-deployment check still apply.
    pub fn put_approved(&self, relative: &str, data: &[u8], mode: u32) -> Result<Status> {
        self.put_with(relative, data, mode, true)
    }

    fn put_with(&self, relative: &str, data: &[u8], mode: u32, approved: bool) -> Result<Status> {
        let status = self.status_with(relative, data, mode, approved)?;
        match status {
            Status::Mode => {
                let file = open_read(&self.target(relative)?, OFlags::NOFOLLOW)?;
                file.set_permissions(Permissions::from_mode(mode))?;
                return Ok(status);
            }
            Status::Unchanged | Status::Preserve | Status::Protected => return Ok(status),
            Status::Create | Status::Replace => {}
        }
        let path = self.target(relative)?;
        let parent = path.parent().expect("a home-relative path has a parent");
        make_directory(parent, 0o700)?;
        let mut original = None;
        if status == Status::Replace {
            let bytes = Self::read(&path)?;
            let backup = self.target(&format!(
                ".local/state/hallow/backups/{}/{relative}",
                random_hex()?
            ))?;
            make_directory(backup.parent().expect("a backup has a parent"), 0o700)?;
            let mut stream = OpenOptions::new()
                .write(true)
                .create_new(true)
                .mode(0o600)
                .custom_flags(flags(OFlags::NOFOLLOW))
                .open(&backup)?;
            stream.write_all(&bytes)?;
            stream.flush()?;
            stream.sync_all()?;
            self.notices.borrow_mut().push_str(&format!(
                "{} {relative} -> {}\n",
                paint("BACKUP"),
                backup.display()
            ));
            self.backups.borrow_mut().push(backup);
            original = Some(bytes);
        }
        // The temporary file is removed when it goes out of scope, as Python's
        // `finally` does; after a rename there is nothing left to remove.
        let mut temporary = tempfile::Builder::new()
            .prefix(".hallow-")
            .tempfile_in(parent)?;
        temporary
            .as_file()
            .set_permissions(Permissions::from_mode(mode))?;
        temporary.write_all(data)?;
        temporary.flush()?;
        temporary.as_file().sync_all()?;
        self.target(relative)?;
        match original {
            None => fs::hard_link(temporary.path(), &path)?,
            Some(original) => {
                if Self::read(&path)? != original {
                    return safety(format!("File changed during deployment: {relative}"));
                }
                fs::rename(temporary.path(), &path)?;
            }
        }
        Ok(status)
    }
}

/// Open for reading with extra flags; std adds `O_CLOEXEC`, as Python's
/// `os.open` does.
fn open_read(path: &Path, extra: OFlags) -> Result<File> {
    Ok(OpenOptions::new()
        .read(true)
        .custom_flags(flags(extra))
        .open(path)?)
}

fn flags(extra: OFlags) -> i32 {
    extra.bits() as i32
}

/// Errors that Python's `Path.exists()` and `Path.is_symlink()` treat as "no".
fn absent(error: &io::Error) -> bool {
    error.kind() == io::ErrorKind::NotFound
        || matches!(
            error.raw_os_error(),
            Some(code) if code == rustix::io::Errno::NOTDIR.raw_os_error()
                || code == rustix::io::Errno::LOOP.raw_os_error()
                || code == rustix::io::Errno::BADF.raw_os_error()
        )
}

fn lstat(path: &Path) -> Result<Option<fs::Metadata>> {
    match fs::symlink_metadata(path) {
        Ok(metadata) => Ok(Some(metadata)),
        Err(error) if absent(&error) => Ok(None),
        Err(error) => Err(error.into()),
    }
}

fn stat(path: &Path) -> Result<Option<fs::Metadata>> {
    match fs::metadata(path) {
        Ok(metadata) => Ok(Some(metadata)),
        Err(error) if absent(&error) => Ok(None),
        Err(error) => Err(error.into()),
    }
}

/// Python's `Path.mkdir(mode, parents=True, exist_ok=True)`: only `path` gets
/// `mode`; missing parents are created with the default mode (0777 less the
/// umask), as `mkdir -p` does.
fn make_directory(path: &Path, mode: u32) -> io::Result<()> {
    match DirBuilder::new().mode(mode).create(path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            let parent = match path.parent() {
                Some(parent) if parent != path => parent,
                _ => return Err(error),
            };
            make_directory(parent, 0o777)?;
            make_directory(path, mode)
        }
        Err(error) if path.is_dir() => {
            drop(error);
            Ok(())
        }
        Err(error) => Err(error),
    }
}

/// 32 random hex digits for a backup directory, like `uuid.uuid4().hex`.
fn random_hex() -> io::Result<String> {
    let mut bytes = [0u8; 16];
    File::open("/dev/urandom")?.read_exact(&mut bytes)?;
    Ok(bytes.iter().map(|byte| format!("{byte:02x}")).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::symlink;

    struct Home {
        // Held so the directory lives as long as the test.
        _directory: tempfile::TempDir,
        path: PathBuf,
    }

    fn home() -> Home {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().canonicalize().unwrap();
        Home {
            _directory: directory,
            path,
        }
    }

    fn files(home: &Home, replacements: &[&str]) -> Files {
        Files::new(&home.path, replacements).unwrap()
    }

    fn mode_of(path: &Path) -> u32 {
        fs::metadata(path).unwrap().permissions().mode() & 0o777
    }

    fn safety_message(result: Result<impl fmt::Debug>) -> String {
        match result {
            Err(Error::Safety(message)) => message,
            other => panic!("expected a safety error, got {other:?}"),
        }
    }

    // Ported from tests/test_safety.py: DeploymentSafety.

    #[test]
    fn new_file_is_private_and_repeat_does_not_rewrite_it() {
        let home = home();
        let files = files(&home, &[]);
        assert_eq!(
            files.put(".config/demo", b"new", 0o600).unwrap(),
            Status::Create
        );
        let path = home.path.join(".config/demo");
        assert_eq!(mode_of(&path), 0o600);
        let before = fs::metadata(&path).unwrap().modified().unwrap();
        assert_eq!(
            files.put(".config/demo", b"new", 0o600).unwrap(),
            Status::Unchanged
        );
        assert_eq!(fs::metadata(&path).unwrap().modified().unwrap(), before);
        assert_eq!(fs::read(&path).unwrap(), b"new");
    }

    #[test]
    fn one_approved_path_is_replaced_with_a_backup() {
        let home = home();
        let files = files(&home, &[]);
        files.put("receipt.json", b"old", 0o600).unwrap();
        assert_eq!(
            files.put("receipt.json", b"new", 0o600).unwrap(),
            Status::Preserve
        );
        assert_eq!(
            files.put_approved("receipt.json", b"new", 0o600).unwrap(),
            Status::Replace
        );
        assert_eq!(fs::read(home.path.join("receipt.json")).unwrap(), b"new");
        let backups = files.backups();
        assert_eq!(fs::read(&backups[0]).unwrap(), b"old");
        assert_eq!(
            files.take_notices(),
            format!("BACKUP receipt.json -> {}\n", backups[0].display())
        );
        assert_eq!(files.take_notices(), "", "each notice is taken once");
        assert_eq!(
            files.status("receipt.json", b"newer", 0o600).unwrap(),
            Status::Preserve,
            "the approval covered only that write"
        );
    }

    #[test]
    fn conflict_is_preserved_without_creating_a_backup() {
        let home = home();
        let files = files(&home, &[]);
        files.put(".config/demo", b"mine", 0o600).unwrap();
        assert_eq!(
            files.put(".config/demo", b"repo", 0o600).unwrap(),
            Status::Preserve
        );
        assert_eq!(fs::read(home.path.join(".config/demo")).unwrap(), b"mine");
        assert!(!home.path.join(".local/state").exists());
    }

    #[test]
    fn explicit_replace_preserves_original_bytes_and_home_relative_path() {
        let home = home();
        let name = ".config/example/settings.json";
        files(&home, &[]).put(name, b"original", 0o600).unwrap();
        let replacing = files(&home, &[name]);
        assert_eq!(
            replacing.put(name, b"repo", 0o600).unwrap(),
            Status::Replace
        );
        assert_eq!(fs::read(home.path.join(name)).unwrap(), b"repo");
        let backups = replacing.backups();
        let [backup] = backups.as_slice() else {
            panic!("expected one backup: {backups:?}");
        };
        assert_eq!(fs::read(backup).unwrap(), b"original");
        assert!(backup.ends_with(name));
        assert_eq!(mode_of(backup), 0o600);
        let directory = backup
            .strip_prefix(home.path.join(".local/state/hallow/backups"))
            .unwrap()
            .components()
            .next()
            .unwrap();
        let directory = directory.as_os_str().to_str().unwrap();
        assert!(directory.len() == 32 && directory.chars().all(|c| c.is_ascii_hexdigit()));
    }

    #[test]
    fn symlink_ancestor_is_protected_even_with_replace_consent() {
        let home = home();
        let outside = home.path.join("outside");
        fs::create_dir(&outside).unwrap();
        fs::write(outside.join("config"), b"keep").unwrap();
        symlink(&outside, home.path.join(".config")).unwrap();
        let replacing = files(&home, &[".config/config"]);
        assert_eq!(
            replacing
                .put(".config/config", b"overwrite", 0o600)
                .unwrap(),
            Status::Protected
        );
        assert_eq!(fs::read(outside.join("config")).unwrap(), b"keep");
    }

    #[test]
    fn dangling_destination_symlink_is_never_followed() {
        let home = home();
        symlink(home.path.join("missing"), home.path.join("config")).unwrap();
        let replacing = files(&home, &["config"]);
        assert_eq!(
            replacing.put("config", b"new", 0o600).unwrap(),
            Status::Protected
        );
        assert!(!home.path.join("missing").exists());
        assert!(
            fs::symlink_metadata(home.path.join("config"))
                .unwrap()
                .is_symlink()
        );
    }

    #[test]
    fn traversal_and_absolute_paths_are_rejected() {
        let home = home();
        let files = files(&home, &[]);
        for value in ["../escape", "/tmp/escape", ".config/../../escape"] {
            assert_eq!(
                safety_message(files.target(value)),
                format!("Unsafe relative path: '{value}'")
            );
        }
    }

    #[test]
    fn identical_launcher_gets_executable_permission_without_replacement() {
        let home = home();
        let files = files(&home, &[]);
        let launcher = b"#!/bin/sh\nexit 0\n";
        files.put(".local/bin/demo", launcher, 0o600).unwrap();
        assert_eq!(
            files.status(".local/bin/demo", launcher, 0o755).unwrap(),
            Status::Mode
        );
        assert_eq!(
            files.put(".local/bin/demo", launcher, 0o755).unwrap(),
            Status::Mode
        );
        assert_eq!(mode_of(&home.path.join(".local/bin/demo")), 0o755);
        assert!(files.backups().is_empty());
    }

    // Further cases from safe_files.py's rules.

    #[test]
    fn relative_paths_normalize_like_python() {
        for (value, expected) in [
            ("a//b/", "a/b"),
            ("./a", "a"),
            ("a/./b", "a/b"),
            ("a/b/.", "a/b"),
            ("..a", "..a"),
        ] {
            assert_eq!(
                relative_path(value).unwrap(),
                Path::new(expected),
                "{value}"
            );
        }
        for value in ["", ".", "./", "//a", "a/../b", ".."] {
            assert!(relative_path(value).is_err(), "{value:?}");
        }
        assert_eq!(
            safety_message(relative_path("it's/..")),
            "Unsafe relative path: \"it's/..\""
        );
    }

    #[test]
    fn approvals_are_normalized_but_compared_with_the_raw_argument() {
        let home = home();
        files(&home, &[]).put("a/b", b"mine", 0o600).unwrap();
        let replacing = files(&home, &["a//b"]);
        assert_eq!(
            replacing.status("a/b", b"repo", 0o600).unwrap(),
            Status::Replace
        );
        assert_eq!(
            replacing.status("a//b", b"repo", 0o600).unwrap(),
            Status::Preserve
        );
    }

    #[test]
    fn a_file_in_place_of_a_parent_directory_is_refused() {
        let home = home();
        fs::write(home.path.join(".config"), b"not a directory").unwrap();
        let files = files(&home, &[".config/demo"]);
        assert_eq!(
            safety_message(files.target(".config/demo")),
            format!("Not a directory: {}", home.path.join(".config").display())
        );
        assert_eq!(
            files.put(".config/demo", b"x", 0o600).unwrap(),
            Status::Protected
        );
        assert_eq!(
            fs::read(home.path.join(".config")).unwrap(),
            b"not a directory"
        );
    }

    #[test]
    fn a_directory_at_the_destination_is_protected() {
        let home = home();
        fs::create_dir(home.path.join("demo")).unwrap();
        let files = files(&home, &["demo"]);
        assert_eq!(files.put("demo", b"x", 0o600).unwrap(), Status::Protected);
        assert!(home.path.join("demo").is_dir());
    }

    #[test]
    fn a_replacement_is_backed_up_even_when_only_bytes_differ() {
        let home = home();
        files(&home, &[])
            .put(".local/bin/tool", b"old", 0o755)
            .unwrap();
        let replacing = files(&home, &[".local/bin/tool"]);
        assert_eq!(
            replacing.put(".local/bin/tool", b"new", 0o755).unwrap(),
            Status::Replace
        );
        assert_eq!(mode_of(&home.path.join(".local/bin/tool")), 0o755);
        assert_eq!(fs::read(&replacing.backups()[0]).unwrap(), b"old");
    }

    #[test]
    fn no_temporary_files_are_left_behind() {
        let home = home();
        let name = ".config/demo";
        files(&home, &[]).put(name, b"one", 0o600).unwrap();
        files(&home, &[name]).put(name, b"two", 0o600).unwrap();
        let leftovers: Vec<_> = fs::read_dir(home.path.join(".config"))
            .unwrap()
            .map(|entry| entry.unwrap().file_name())
            .filter(|name| name.to_string_lossy().starts_with(".hallow-"))
            .collect();
        assert!(leftovers.is_empty(), "{leftovers:?}");
    }

    #[test]
    fn only_the_last_directory_gets_mode_0700() {
        let home = home();
        let files = files(&home, &[]);
        let path = files.directory("one/two/three").unwrap();
        assert_eq!(mode_of(&path), 0o700);
        // Parents get the default mode, like `mkdir -p` and Python's mkdir(parents=True).
        let reference = home.path.join("reference");
        fs::create_dir(&reference).unwrap();
        assert_eq!(mode_of(&home.path.join("one")), mode_of(&reference));
        assert_eq!(mode_of(&home.path.join("one/two")), mode_of(&reference));
        assert_eq!(files.directory("one/two/three").unwrap(), path);
    }

    #[test]
    fn reads_refuse_symlinks_and_special_files() {
        let home = home();
        fs::write(home.path.join("real"), b"data").unwrap();
        symlink("real", home.path.join("link")).unwrap();
        assert!(matches!(
            Files::read(&home.path.join("link")),
            Err(Error::Io(_))
        ));
        assert_eq!(
            safety_message(Files::read(&home.path)),
            format!("Not a regular file: {}", home.path.display())
        );
        let fifo = home.path.join("fifo");
        let made = std::process::Command::new("mkfifo")
            .arg(&fifo)
            .status()
            .unwrap();
        assert!(made.success());
        // A FIFO with no writer would block a plain open; the bounded read doesn't.
        assert_eq!(
            safety_message(Files::read_bounded(&fifo, 10)),
            format!("Not a regular file: {}", fifo.display())
        );
    }

    #[test]
    fn bounded_reads_enforce_the_limit() {
        let home = home();
        let path = home.path.join("data");
        fs::write(&path, b"12345").unwrap();
        assert_eq!(Files::read_bounded(&path, 5).unwrap(), b"12345");
        assert_eq!(
            safety_message(Files::read_bounded(&path, 4)),
            format!("File exceeds 4 bytes: {}", path.display())
        );
    }

    #[test]
    fn status_tokens_match_python() {
        let tokens: Vec<_> = [
            Status::Create,
            Status::Unchanged,
            Status::Mode,
            Status::Replace,
            Status::Preserve,
            Status::Protected,
        ]
        .map(Status::as_str)
        .into();
        assert_eq!(
            tokens,
            [
                "create",
                "unchanged",
                "mode",
                "replace",
                "preserve",
                "protected"
            ]
        );
    }
}
