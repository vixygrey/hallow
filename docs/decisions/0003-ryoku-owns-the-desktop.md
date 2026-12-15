# ADR-0003: Ryoku owns the desktop and its files, and Hallow lays its changes over them through user_edits

**Status:** Superseded by [ADR-0006](0006-ryoku-files-by-ryokus-own-mechanisms.md)
**Date:** 2026-12-14, in UTC
**Refs:** [#61](https://github.com/vixygrey/hallow/pull/61), [#204](https://github.com/vixygrey/hallow/issues/204)

## Context

Ryoku provides Hallow's desktop: compositors, shell, bars, launcher, Hub, lock screen, the SDDM theme, and app theming through matugen.
It writes its own configuration into `~/.config` at every login, and its module refuses Home Manager files under `~/.config/ryoku`, except under `~/.config/ryoku/user_edits/`, which it lays on top last.
When Hallow wrote `starship.toml`, `yazi/yazi.toml`, and `btop/btop.conf` directly, Ryoku and Home Manager fought over the same files; moving them into `user_edits` ended that (#204, 2026-12-13, after reading Ryoku-on-NixOS's module and materializer).
This record writes down that decision; it changes nothing.

## Decision

- Ryoku owns the desktop and `~/.config/ryoku`.
- Home Manager never writes a file Ryoku materializes into `~/.config`. Hallow's version of such a file goes into `~/.config/ryoku/user_edits/`, and Ryoku applies it.
- Hallow never writes inside `~/.config/ryoku` otherwise.
- Hallow adds Estate on top without touching Ryoku's files: a Ryoku user theme, the Estate rice, the `estate-look` login service, and Hallow's own sigils for apps Ryoku doesn't configure. Where matugen also themes an app, Hallow's sigil wins.

## Consequences

Ryoku updates and Hallow's configuration don't overwrite each other.
A change in `user_edits` reaches `~/.config` only at the next login, or after `systemctl --user restart ryoku-materialize`.
Hallow depends on Ryoku keeping `user_edits` and its materializing behaviour; a change in either needs a new record.
Anyone adding configuration must first check whether Ryoku ships that file.

## Alternatives considered

- **Home Manager writes every file directly:** one mechanism, but Ryoku overwrites the files at login, and Home Manager refuses to replace files it didn't create.
- **Drop Ryoku and configure the desktop with Home Manager alone:** full control, but Hallow would have to maintain the whole desktop that Ryoku provides.
