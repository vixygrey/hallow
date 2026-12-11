//! The catalog, circles, palette, and dotfiles, embedded at build time under their
//! repository-relative names (#107). There is no data directory to discover at run
//! time, so a binary is always a complete, reviewable rite.

/// One embedded repository file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct File {
    /// Repository-relative path, for example `catalog/core.json`.
    pub name: &'static str,
    /// The file's bytes as committed.
    pub bytes: &'static [u8],
}

include!(concat!(env!("OUT_DIR"), "/embedded.rs"));

/// Every embedded file: the catalog, circles, palette, then dotfiles.
pub fn all() -> impl Iterator<Item = &'static File> {
    CATALOG
        .iter()
        .chain([&PROFILES, &PALETTE])
        .chain(DOTFILES.iter())
}

/// The embedded file with this repository-relative name.
pub fn file(name: &str) -> Option<&'static File> {
    all().find(|file| file.name == name)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::build_data;
    use std::path::{Path, PathBuf};

    fn root() -> &'static Path {
        Path::new(env!("CARGO_MANIFEST_DIR"))
    }

    fn names(files: &[File]) -> Vec<PathBuf> {
        files.iter().map(|file| PathBuf::from(file.name)).collect()
    }

    /// A unique scratch directory, removed when dropped.
    struct Scratch(PathBuf);

    impl Scratch {
        fn new(label: &str) -> Self {
            let path = std::env::temp_dir()
                .join(format!("hallow-embedded-{label}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&path);
            std::fs::create_dir_all(&path).unwrap();
            Scratch(path)
        }

        fn file(&self, relative: &str) {
            let path = self.0.join(relative);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, relative).unwrap();
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn embedded_bytes_equal_the_files_on_disk() {
        for file in all() {
            let on_disk = std::fs::read(root().join(file.name)).unwrap();
            assert!(file.bytes == on_disk, "{} differs from disk", file.name);
        }
    }

    #[test]
    fn every_data_file_is_embedded_in_python_order() {
        let (dotfiles, _) = build_data::dotfiles(root()).unwrap();
        assert!(!dotfiles.is_empty());
        assert_eq!(names(DOTFILES), dotfiles);
        assert_eq!(names(CATALOG), build_data::catalog(root()).unwrap());
        assert_eq!(PROFILES.name, build_data::PROFILES);
        assert_eq!(PALETTE.name, build_data::PALETTE);
    }

    #[test]
    fn catalog_names_are_the_ones_the_digest_uses() {
        let names: Vec<_> = CATALOG.iter().map(|file| file.name).collect();
        assert_eq!(names, ["catalog/core.json", "catalog/extended.json"]);
    }

    #[test]
    fn files_are_looked_up_by_repository_relative_name() {
        assert_eq!(file("profiles.json"), Some(&PROFILES));
        assert_eq!(
            file("dotfiles/.zshrc").map(|file| file.name),
            Some("dotfiles/.zshrc")
        );
        assert_eq!(file("setup.py"), None);
    }

    #[test]
    fn dotfiles_sort_component_by_component_like_python() {
        let scratch = Scratch::new("order");
        for name in ["a.b/x", "a-b/x", "a/b/x", "a/c", ".z", "a/.h"] {
            scratch.file(&format!("dotfiles/{name}"));
        }
        let (files, _) = build_data::dotfiles(&scratch.0).unwrap();
        let files: Vec<_> = files
            .iter()
            .map(|path| path.display().to_string())
            .collect();
        // Python's sorted(Path.rglob("*")) order; a plain string sort would put
        // "a-b" and "a.b" before "a/".
        assert_eq!(
            files,
            [
                "dotfiles/.z",
                "dotfiles/a/.h",
                "dotfiles/a/b/x",
                "dotfiles/a/c",
                "dotfiles/a-b/x",
                "dotfiles/a.b/x"
            ]
        );
    }

    #[test]
    fn a_symlink_inside_dotfiles_is_refused() {
        let scratch = Scratch::new("inner-link");
        scratch.file("dotfiles/.config/real");
        std::os::unix::fs::symlink("real", scratch.0.join("dotfiles/.config/link")).unwrap();
        assert_eq!(
            build_data::dotfiles(&scratch.0).unwrap_err(),
            "Repository dotfile must not be a symlink: \"dotfiles/.config/link\""
        );
    }

    #[test]
    fn a_symlinked_dotfiles_directory_is_refused() {
        let scratch = Scratch::new("outer-link");
        scratch.file("elsewhere/.zshrc");
        std::os::unix::fs::symlink("elsewhere", scratch.0.join("dotfiles")).unwrap();
        assert_eq!(
            build_data::dotfiles(&scratch.0).unwrap_err(),
            "Repository dotfiles directory must not be a symlink"
        );
    }
}
