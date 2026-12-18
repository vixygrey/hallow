# ADR-0006: Hallow delivers each file Ryoku also manages through the mechanism Ryoku provides for that kind of file

**Status:** Superseded by [ADR-0018](0018-noctalia-on-hyprland.md)
**Date:** 2026-12-15, in UTC
**Refs:** Supersedes [ADR-0003](0003-ryoku-owns-the-desktop.md); [#261](https://github.com/vixygrey/hallow/issues/261), with the approach agreed in [this comment](https://github.com/vixygrey/hallow/issues/261#issuecomment-7722547628)

## Context

[ADR-0003](0003-ryoku-owns-the-desktop.md) put Hallow's versions of `starship.toml`, `fastfetch/config.jsonc`, `yazi/yazi.toml`, `yazi/theme.toml` and `btop/btop.conf` in `~/.config/ryoku/user_edits/` as Home Manager files, for Ryoku to lay over its own.
Its Consequences said a change in Ryoku's `user_edits` or materializing behaviour needs a new record.

On a fresh `dev-laptop` install on 2026-12-14, the yazi and btop overlay files each differed from their live copies, `fastfetch` showed Ryoku's readout, and `ryoku doctor` reported moving Hallow's Fastfetch and Starship files out of the overlay.
Reading Ryoku-on-NixOS at `aef63d7` explains why:

- **The overlay skips symlinks.** The NixOS materializer runs `ryoku materialize`, whose overlay step lays only regular files (`ryoku/cli/internal/sys/useredits.go`, `UserEditFiles`). Home Manager places every file as a symlink into the Nix store.
- **Fastfetch and Starship are live-owned seeds.** Ryoku writes `fastfetch/config.jsonc` and `starship.toml` once, only where nothing is present, and then treats them as the user's: the overlay refuses them (`sys.LiveOwnedConfig`), and `ryoku doctor` removes them from `user_edits` (`doctor/reconcile_useredits.go`). Home Manager put the links back on its next activation, so each `ryoku doctor` run undid each switch.
- **The Hub writes those two files by renaming a new file over the path** (`hub/backend/desktop.go`, `atomicWrite`), which replaces a symlink with a regular file.
- **Yazi's theme is rendered, not shipped.** Ryoku-on-NixOS ships `yazi/yazi.toml` but no `yazi/theme.toml` (`nix/packages/ryoku-desktop-data.nix`). Its palette engine, matugen, writes `theme.toml` from a template on every palette render, while Yazi is on in its per-app roster, which it is by default (`shell/matugen/apps.toml`, `hub/backend/matugen.go`). A test of this record's first version on `dev-laptop` showed the render overwriting the copy laid from `user_edits`.
- **The Fastfetch readout is generated.** Ryoku's `ryoku-fastfetch` wrapper shows a copy of `config.jsonc`, re-tinted with the wallpaper palette unless the Fastfetch palette is `fixed` (`apps/fastfetch/ryoku-fastfetch`).

Ryoku provides other ways in for each kind of file:

- A rice can carry a Fastfetch config, `assets.fastfetchStyle`, which applying the rice copies into `config.jsonc` (`hub/backend/rice.go`, lines 1263-1265). It ignores a failed copy.
- The Hub reads Starship layouts from `~/.config/starship/layouts/<id>.toml`, and `ryoku-hub starship set <id>` writes the chosen one to `starship.toml` (`hub/backend/starship.go`). Ryoku's materializer prunes only paths in its own manifest, so a layout it didn't ship stays. Ryoku-on-NixOS doesn't install Ryoku's own layouts, so until a layout is selected, the Hub's default, `pill`, is missing, and `ryoku-hub starship palette` fails.
- The per-app roster is a switch for each app in the Hub. `ryoku-hub matugen set <json>` merges the given settings into it, keeping the apps it doesn't name (`hub/backend/matugen.go`). A rice can carry the roster too, as `look.matugen`, but applying it replaces the whole roster (`hub/backend/rice.go`, `overlayStore`).

The symlink skip contradicts Ryoku-on-NixOS's own assertion message, which directs Home Manager overrides to `user_edits` (`nix/modules/runtime-state-ownership.nix`), and its own test (`nix/tests/installer-options.nix`). That is reported upstream separately; this record describes Ryoku as it behaves.

## Decision

- Ryoku owns the desktop and `~/.config/ryoku`, as before.
- **Files Ryoku lays from its own copy at every materialize** (today `yazi/yazi.toml` and `btop/btop.conf`): Hallow's version goes into `~/.config/ryoku/user_edits/` as a regular file, copied by a Home Manager activation step on each switch. A list of what was copied, kept in `~/.local/state/hallow/user-edits`, lets a later switch remove a file Hallow no longer ships.
- **Files Ryoku's palette engine renders** (today `yazi/theme.toml`): Hallow's version goes into `user_edits` the same way, so Ryoku lays it at each login. `estate-look` turns that app off in the per-app roster with `ryoku-hub matugen set`, before anything renders, so the render leaves Hallow's file alone. Apps whose rendered colours go to a file Hallow doesn't replace, such as btop's and Kitty's, stay on.
- **Files Ryoku seeds once and then treats as the user's** (today `fastfetch/config.jsonc` and `starship.toml`): Hallow never writes them, in `user_edits` or at their live path. It hands its version to the Ryoku mechanism for that file:
  - Fastfetch: the Estate rice carries Hallow's config as `assets.fastfetchStyle`. `estate-look` installs it beside the rice, applies the rice, checks that `config.jsonc` now matches, and pins the Fastfetch palette to `fixed`.
  - Starship: Home Manager installs Hallow's prompt as `~/.config/starship/layouts/estate.toml`, a file Ryoku doesn't ship. `estate-look` selects the `estate` layout, then pins the Starship palette to `fixed`.
- Hallow writes inside `~/.config/ryoku` only in `user_edits/` and in `rices/estate/`, where `estate-look` installs the Estate rice the way the Hub installs one.
- Home Manager may add files Ryoku doesn't ship, including in folders Ryoku also writes to, such as `~/.config/starship/layouts/`. It never writes a file Ryoku ships or seeds.
- Anyone adding a configuration file first checks which kind it is in Ryoku's source: laid every time, rendered by the palette engine, seeded once, or not shipped.

## Consequences

Hallow's yazi, btop, Fastfetch and Starship configs reach the live files, and `ryoku doctor` and Home Manager no longer undo each other.

- **yazi and btop:** a change reaches `~/.config` at the next login, or right away with `systemctl --user restart ryoku-materialize`. Removing one from Hallow removes its copy at the next switch.
- **Yazi's colours** are Hallow's theme and no longer follow the palette. Turning Yazi back on in the Hub's per-app roster lasts until the next login that reapplies Estate. On the first login after Yazi is turned off, a render may already have overwritten the theme before `estate-look` ran; the next login, or `systemctl --user restart ryoku-materialize`, lays Hallow's copy again.
- **Fastfetch and Starship:** a change reaches the machine at the next login after the switch, when `estate-look` sees its inputs changed. Changes made in the Hub stay until then; that reapply replaces them, as it already does for Hub changes to the theme and rice. The `fixed` palettes mean the readout and prompt don't follow the wallpaper.
- `estate-look` now fails if the rice didn't install the Fastfetch config, since Ryoku doesn't report that failure itself.
- Hallow depends on Ryoku keeping `assets.fastfetchStyle`, the Starship layouts folder, `ryoku-hub fastfetch palette`, `ryoku-hub starship palette`, `ryoku-hub starship set`, `ryoku-hub matugen set` and the per-app roster's `yazi` key, as well as `user_edits`. A change in any needs a new record.
- If Ryoku-on-NixOS starts laying symlinks from `user_edits`, the copy step could go back to plain Home Manager files; that would be a new record too.

## Alternatives considered

- **Home Manager links at the live paths of Fastfetch and Starship:** Ryoku's materializer leaves a symlink in a seed's place, but the Hub's atomic rename would replace the link, and the next switch would hit Home Manager's backup of that file, failing once a `.pre-hm` copy exists. Fastfetch would still be re-tinted unless its palette were pinned.
- **Letting the palette engine theme Yazi:** Hallow would drop its `theme.toml` and keep Yazi following the palette, but Yazi's look would be Ryoku's template in Estate colours, not Hallow's theme.
- **Carrying the roster in the Estate rice (`look.matugen`):** applying the rice replaces the whole roster, so each reapply would also reset every other app the user had turned off in the Hub.
- **Seeding Fastfetch and Starship once, then leaving them to the user:** the Hub stays fully usable, but Hallow's later changes never reach a machine that already has the files.
- **Dropping Hallow's Fastfetch and Starship configs:** simplest, but loses a deliberate part of Estate.
- **Waiting for Ryoku to lay symlinks from `user_edits`:** leaves yazi and btop unthemed by Hallow until then, and doesn't help Fastfetch or Starship, which the overlay refuses either way.
