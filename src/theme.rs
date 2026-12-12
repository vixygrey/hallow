//! Sigils: where each dotfile deploys (#120). The Ryoku fixed theme over
//! ryogami and the desktop wallpaper follow with #131.

use crate::embedded;
use std::path::{Component, Path};

/// Ryoku regenerates its own Kitty and Yazi files on updates, so those are
/// forked through its `user_edits` overlay.
const RYOKU_OWNED_CONFIG: [&str; 2] = ["kitty", "yazi"];

/// Ryoku's doctor can remove Starship and Fastfetch overlay forks, so the
/// managed Zsh loads Hallow's copies from `~/.config/hallow` instead.
const SHELL_CONFIG: [&str; 2] = ["fastfetch", "starship.toml"];

/// `theme_destination`: the home-relative path a dotfile deploys to.
pub fn destination(relative: &str) -> String {
    let parts: Vec<&str> = Path::new(relative)
        .components()
        .filter_map(|component| match component {
            Component::Normal(part) => part.to_str(),
            _ => None,
        })
        .collect();
    if let [".config", tool, rest @ ..] = parts.as_slice() {
        let overlay = if RYOKU_OWNED_CONFIG.contains(tool) {
            Some(".config/ryoku/user_edits")
        } else if SHELL_CONFIG.contains(tool) {
            Some(".config/hallow")
        } else {
            None
        };
        if let Some(overlay) = overlay {
            return [overlay, tool]
                .into_iter()
                .chain(rest.iter().copied())
                .collect::<Vec<_>>()
                .join("/");
        }
    }
    relative.to_string()
}

/// `dotfile_sources`: every dotfile's destination and bytes, in repository
/// order.
pub fn dotfiles() -> impl Iterator<Item = (String, &'static [u8])> {
    embedded::DOTFILES.iter().map(|file| {
        let relative = file
            .name
            .strip_prefix("dotfiles/")
            .expect("embedded under dotfiles/");
        (destination(relative), file.bytes)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn destinations_match_theme_destination() {
        for (relative, expected) in [
            (
                ".config/kitty/kitty.conf",
                ".config/ryoku/user_edits/kitty/kitty.conf",
            ),
            (
                ".config/yazi/theme.toml",
                ".config/ryoku/user_edits/yazi/theme.toml",
            ),
            (".config/starship.toml", ".config/hallow/starship.toml"),
            (
                ".config/fastfetch/config.jsonc",
                ".config/hallow/fastfetch/config.jsonc",
            ),
            (".config/bat/config", ".config/bat/config"),
            (".config/kitty", ".config/ryoku/user_edits/kitty"),
            (".config", ".config"),
            (".zshrc", ".zshrc"),
            ("kitty/kitty.conf", "kitty/kitty.conf"),
        ] {
            assert_eq!(destination(relative), expected, "{relative}");
        }
    }

    #[test]
    fn every_dotfile_is_listed_in_order() {
        let names: Vec<String> = dotfiles().map(|(name, _)| name).collect();
        assert_eq!(
            names.first().map(String::as_str),
            Some(".config/bat/config")
        );
        assert_eq!(names.last().map(String::as_str), Some(".zshrc"));
        assert!(names.contains(&".config/hallow/starship.toml".to_string()));
        assert_eq!(names.len(), embedded::DOTFILES.len());
    }
}
