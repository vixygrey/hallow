//! Finds the repository data Hallow embeds at build time. `build.rs` uses this
//! to generate the embedded tables, and the library includes it in its tests,
//! so the rules that fail a build are tested like any other code.

use std::fs;
use std::path::{Path, PathBuf};

/// Circle definitions, embedded under this repository-relative name.
pub const PROFILES: &str = "profiles.json";

/// The Dracula-Sakura palette, embedded under this repository-relative name.
pub const PALETTE: &str = "theme/palette.json";

/// Catalog files, `catalog/*.json`, sorted by name as `catalog_paths()` sorts them.
pub fn catalog(root: &Path) -> Result<Vec<PathBuf>, String> {
    let directory = root.join("catalog");
    let entries = fs::read_dir(&directory)
        .map_err(|error| format!("Cannot read {}: {error}", directory.display()))?;
    let mut names = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|error| format!("Cannot read the catalog directory: {error}"))?;
        let path = entry.path();
        if path
            .extension()
            .is_some_and(|extension| extension == "json")
        {
            names.push(Path::new("catalog").join(entry.file_name()));
        }
    }
    names.sort();
    Ok(names)
}

/// Every regular file under `dotfiles/`, as repository-relative paths, plus every
/// directory walked (so the build reruns when a file is added).
///
/// Mirrors `dotfile_sources()`: a symlinked `dotfiles/` or any symlink inside it
/// is refused, other non-regular entries are skipped, and files are ordered the
/// way Python's `sorted(Path.rglob("*"))` orders them, component by component.
pub fn dotfiles(root: &Path) -> Result<(Vec<PathBuf>, Vec<PathBuf>), String> {
    let top = Path::new("dotfiles");
    let metadata = fs::symlink_metadata(root.join(top))
        .map_err(|error| format!("Cannot read the dotfiles directory: {error}"))?;
    if metadata.file_type().is_symlink() {
        return Err("Repository dotfiles directory must not be a symlink".to_string());
    }
    let mut files = Vec::new();
    let mut directories = vec![top.to_path_buf()];
    let mut pending = vec![top.to_path_buf()];
    while let Some(directory) = pending.pop() {
        let entries = fs::read_dir(root.join(&directory))
            .map_err(|error| format!("Cannot read {}: {error}", directory.display()))?;
        for entry in entries {
            let entry = entry.map_err(|error| format!("Cannot read a dotfile entry: {error}"))?;
            let relative = directory.join(entry.file_name());
            let kind = entry
                .file_type()
                .map_err(|error| format!("Cannot read {}: {error}", relative.display()))?;
            if kind.is_symlink() {
                return Err(format!(
                    "Repository dotfile must not be a symlink: {:?}",
                    relative.display().to_string()
                ));
            }
            if kind.is_dir() {
                directories.push(relative.clone());
                pending.push(relative);
            } else if kind.is_file() {
                files.push(relative);
            }
        }
    }
    files.sort();
    directories.sort();
    Ok((files, directories))
}
