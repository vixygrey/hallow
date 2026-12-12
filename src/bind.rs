//! Binding (#127): `Setup.apply()`. Take the setup lock, plan again inside it,
//! refuse if anything new blocks, then run each step in order.

use crate::files::{Error, Files, Result};
use rustix::fs::OFlags;
use std::fs::{File, OpenOptions, TryLockError};
use std::os::unix::fs::OpenOptionsExt;

/// The setup lock, relative to home.
pub const LOCK: &str = ".local/state/hallow/lock";

/// Why a second rite stops while another holds the lock.
pub const LOCK_HELD: &str =
    "Another rite already holds the circle (setup lock); let it finish first";

/// Take the setup lock, creating it (mode 0600, never through a symlink) if
/// needed. It is held until the returned file is dropped. The lock is an
/// advisory `flock`, the same one the Python rite takes, so the two exclude
/// each other.
pub fn lock(files: &Files) -> Result<File> {
    let path = files.target(LOCK)?;
    files.directory(".local/state/hallow")?;
    let file = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .mode(0o600)
        .custom_flags(OFlags::NOFOLLOW.bits() as i32)
        .open(path)?;
    match file.try_lock() {
        Ok(()) => Ok(file),
        Err(TryLockError::WouldBlock) => Err(Error::Safety(LOCK_HELD.to_string())),
        Err(TryLockError::Error(error)) => Err(error.into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    fn home() -> (tempfile::TempDir, Files) {
        let root = tempfile::tempdir().unwrap();
        let files = Files::new(root.path(), Vec::<String>::new()).unwrap();
        (root, files)
    }

    fn mode(path: &std::path::Path) -> u32 {
        std::fs::metadata(path).unwrap().permissions().mode() & 0o777
    }

    #[test]
    fn the_lock_is_private_and_excludes_a_second_rite() {
        let (root, files) = home();
        let held = lock(&files).unwrap();
        let path = root.path().join(LOCK);
        assert_eq!(mode(&path), 0o600);
        assert_eq!(mode(path.parent().unwrap()), 0o700);
        let second = lock(&files).unwrap_err();
        assert_eq!(second.to_string(), LOCK_HELD);
        drop(held);
        lock(&files).expect("a finished rite releases the lock");
    }

    #[test]
    fn the_lock_never_follows_a_symlink() {
        let (root, files) = home();
        let state = root.path().join(".local/state/hallow");
        std::fs::create_dir_all(&state).unwrap();
        let elsewhere = root.path().join("elsewhere");
        std::os::unix::fs::symlink(&elsewhere, state.join("lock")).unwrap();
        let error = lock(&files).unwrap_err();
        assert!(
            error.to_string().starts_with("Refusing symlink: "),
            "{error}"
        );
        assert!(!elsewhere.exists());
    }
}
