---
status: accepted
date: 2026-12-20
area: desktop
scope: repo
---

# The desktop

Hallow's desktop is Ryoku 2.x on CachyOS, over Noctalia on NixOS or Umbriel.
Ryoku owns the desktop and `~/.config/ryoku`; Hallow hands its look to Ryoku's own mechanisms, and places as plain files only the configs Ryoku doesn't ship.
The cost is that Hallow depends on Ryoku's rice, theme, palette-engine, Starship and Fastfetch commands and on `user_edits`, and a Hub change to anything the Estate rice carries lasts until the next `./install` that changes it.

## Decision

[design.md](../design.md#desktop) holds how each kind of file reaches the machine, read from Ryoku 2.0.4's source, and what it costs.
Until the cut-over in #347, the NixOS hosts keep Noctalia on Hyprland, with Home Manager writing every desktop file, as design.md also describes.

- Each file goes in through the way Ryoku provides for its kind, which `ryoku owner` reports: a fork in `~/.config/ryoku/user_edits/` for a file Ryoku lays on every update, `kitty/user.conf` for kitty, the Estate rice for the seeds Ryoku hands to you once, and a plain copy for a file Ryoku doesn't ship.
- The Estate rice carries Helix as your editor, merged into your Hub environment and default apps, never replacing them.
- Hallow never writes your own files, `hypr/user.lua` and `zsh/user.zsh`.
- Anyone adding a configuration file first checks which kind it is with `ryoku owner`, or in Ryoku's source.

## Options considered

- **Ryoku on CachyOS (chosen):** Ryoku's look, apps and Hub, on the system Ryoku is made for.
- **Noctalia on Hyprland, on NixOS:** Hallow owned every file, but wrote and kept its own keybindings, bar and lock screen, and the maintainer doesn't want to work in it.
- **Ryoku on NixOS:** Ryoku's `user_edits` skips Home Manager's symlinks, and its seeds fought Home Manager on every switch.
- **Umbriel:** its open gaming bugs are where `gaming` lives.

## Consequences

- `./install` applies the look only from inside a Ryoku session, and says so when run outside one.
- A change to how Ryoku treats a file Hallow places, or to a command Hallow calls, needs this record revisited; `ryoku update` is tried on `dev-laptop` first.

## History

- 2026-12-18: decided as ADR-0018; [its last text](https://github.com/vixygrey/hallow/blob/19a098a90da6614dac76b2b60c8a5886fb422e0a/docs/decisions/0018-noctalia-on-hyprland.md).
- 2026-12-19: moved from ADR-0018 to this topic file, with its detail in [design.md](../design.md).
- 2026-12-20: rewritten in #347 for Ryoku 2.x on CachyOS; [the last text](https://github.com/vixygrey/hallow/blob/80fe14c6135f6a9ef5ca665e030606ab97d5611a/docs/decisions/desktop.md).
