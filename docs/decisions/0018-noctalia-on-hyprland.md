# ADR-0018: Hallow's desktop is Noctalia on Hyprland, configured by Home Manager, with every colour from palette.json

**Status:** Accepted
**Date:** 2026-12-18, in UTC
**Refs:** [#333](https://github.com/vixygrey/hallow/issues/333), with the design agreed in [this comment](https://github.com/vixygrey/hallow/issues/333#issuecomment-7831124870); supersedes [ADR-0006](0006-ryoku-files-by-ryokus-own-mechanisms.md) and [ADR-0016](0016-pin-ryoku-to-a-commit.md); amends [ADR-0012](0012-committed-flake-lock.md)

## Context

Hallow's desktop has been Ryoku-on-NixOS: its compositors, shell, Hub, lock screen, SDDM theme and matugen app theming.
[ADR-0006](0006-ryoku-files-by-ryokus-own-mechanisms.md) delivers each Hallow file through the mechanism Ryoku provides for its kind, and [ADR-0016](0016-pin-ryoku-to-a-commit.md) pins Ryoku to a commit so its updater can't move a machine.
That indirection is most of Hallow's desktop code: `estate-look`, the Estate rice, the `user_edits` copy step, and the Starship and Fastfetch layouts.

Ryoku 2.0.0 ("Hyperion") moved to one rolling branch and a new desktop.
It switched and showed the Estate look correctly on `dev-laptop` on 2026-12-18 (#332), but the maintainer doesn't want to follow the direction Ryoku has taken, so #332 closed unmerged.

The Noctalia suite from `noctalia-dev` was read on 2026-12-18, from its source and docs and from Hallow's nixpkgs; nothing was built:

- **Noctalia** is a desktop shell: bar, dock, launcher, control center, notifications, wallpaper, lock screen, idle and session actions, clipboard history and OSDs.
  Version 5 is native Wayland and OpenGL ES, with no Qt or Quickshell.
  Upstream is at 5.8.0, and Hallow's nixpkgs has 5.6.0.
  Home Manager 26.11 has a `programs.noctalia` module.
- **Its scope** leaves compositor configuration and dotfiles alone, and rules out compatibility aliases for renamed settings, so an update can make a config invalid.
  The Home Manager module checks the config at build time (`checkConfig`, on by default).
- **Its palette** is a JSON file (format 2) setting 15 colour roles and the terminal colours, which the module takes as `programs.noctalia.customPalettes`.
  Its runtime templates can also write other apps' colour files, and its docs warn that they clash with configs Home Manager manages.
- **Noctalia Greeter** is a login screen for greetd that matches the shell; nixpkgs has 1.7.1, and NixOS has `services.greetd`.
- **Umbriel**, the suite's compositor, is at 1.1.0, and nixpkgs has only an untagged snapshot.
  Its open issues include a lockup with VRR under gamescope, HDR corruption from gamescope, a freeze during Xwayland gaming, and raw mouse input not reaching Xwayland games.
- **Hyprland** 0.57.2 is in Hallow's nixpkgs, with Home Manager's `wayland.windowManager.hyprland` module; Hallow already runs it under Ryoku.

## Decision

- **The desktop is Noctalia on Hyprland, on every host.** Ryoku leaves `flake.nix`, `flake.lock` and every module.
- **Packages come from nixpkgs:** Noctalia, Noctalia Greeter and Hyprland, moved by lock updates like every other package.
  An upstream flake replaces a nixpkgs package only through its own issue, when a fix can't wait.
- **Home Manager writes every desktop file directly:** the Hyprland config through `wayland.windowManager.hyprland`, and Noctalia's settings through `programs.noctalia`, with `checkConfig` left on.
  Nothing else owns a file Hallow writes, so the `user_edits` copy step, the Estate rice, the Starship layout and `estate-look` go.
- **Every colour comes from `theme/palette.json`** ([ADR-0009](0009-palette-from-gildframe.md)).
  Nix generates the Estate palette for Noctalia and the greeter from it, through `estate/palette.nix`, and Noctalia selects it as its custom palette.
  Hyprland's borders and GTK's named colours come from the same file; kitty, yazi, btop, Starship, Fastfetch and the rest keep their hand-drawn sigils, which `./scripts/check-palette` holds to it.
  Qt apps follow the GTK theme.
- **Noctalia's runtime templates stay off** (`enable_builtin_templates = false`), so nothing but Home Manager writes app colours.
- **Login goes through greetd and Noctalia Greeter**, in place of Ryoku's SDDM theme; Noctalia's lock screen replaces qylock.
- **Machines still don't update their own inputs** ([ADR-0012](0012-committed-flake-lock.md)). With Ryoku gone, no input is pinned to a commit, and `nix flake update` again moves every input; the weekly lock update (#311) needs no special case.

## Consequences

- Hallow owns its whole desktop: keybindings, window rules, animations, the bar's layout and the lock screen are Hallow's to write and keep, where Ryoku provided them before.
  That is new work, and new code to maintain.
- A change to a desktop file reaches the machine at the next switch, with no login-time service and no second owner to undo it.
- The Estate look no longer depends on Ryoku commands, and the folders Ryoku owned (`~/.config/ryoku`) are no longer touched.
- Noctalia's settings panel still works, and its changes stay until the next switch replaces the settings file.
- **Upgrades:** a renamed or removed Noctalia setting fails the build, not the desktop, as long as `checkConfig` does what its docs say; that is checked on `dev-laptop` before this lands.
  A regression that isn't a setting, such as a rendering bug, only shows on a machine, so a lock update that moves Noctalia is switched on `dev-laptop` first.
- nixpkgs trails Noctalia's releases (5.6.0 against 5.8.0 on 2026-12-18), so its fixes arrive later than upstream's.
- One compositor everywhere means one config, and `dev-laptop` tests what `gaming` runs.
- Wallpaper-driven colours go: Noctalia could derive a palette from the wallpaper, but Hallow's palette is always Estate.
- Zen no longer follows Estate: Ryoku's palette bridge extension went with Ryoku, so Zen shows its own theme until Hallow gives it one (#334).
- Ryoku's extra packages go with it, unless Hallow installs them itself: Nautilus, mpv, Docker, QEMU and the shell tools stay; system-wide Node, Python, uv and gcc, `gh`, fish, neovim and Ryoku's extra fonts and cursor themes don't.
- **Existing machines** keep Ryoku's leftovers after the switch: `~/.config/ryoku`, the files Ryoku materialized into `~/.config`, and Ryoku's state.
  Where a leftover file sits at a path Hallow now writes, Home Manager moves it aside with a `.pre-hm` suffix, and stops the switch only if that backup already exists.
  The README lists what to remove.

## Alternatives considered

- **Stay on Ryoku, following its rolling `main`** (ADR-0017 in #332): tested and working, but it follows a direction the maintainer doesn't want, and keeps the `user_edits` indirection.
- **Stay on Ryoku 1.0.7:** no new desktop, but its line is archived, and fixes stop.
- **Umbriel on the dev hosts, Hyprland on `gaming`:** Noctalia's own compositor, but two compositor configs, and `dev-laptop` couldn't test `gaming`'s.
- **Umbriel everywhere:** one config, but its open gaming bugs (VRR under gamescope, Xwayland freezes, raw mouse input) are where `gaming` lives, and nixpkgs has no release of it. Revisit in a new issue once those are fixed.
- **Noctalia from its upstream flake:** newer releases and Noctalia's own modules, but another moving input, against "Prefer nixpkgs".
- **Noctalia's templates for app colours:** less Nix, but Noctalia writes into files at runtime, which clashes with Home Manager's, and two sources of colour can disagree.
- **Another Quickshell shell, such as DankMaterialShell or Caelestia:** not chosen; Noctalia is native, packaged in nixpkgs and Home Manager, and takes a custom palette directly.
- **A hand-built bar, launcher and notifications:** most control, but many more pieces to configure and theme, for what Noctalia already provides.
