---
status: accepted
area: desktop
scope: repo
---

# The desktop

Hallow's desktop is Ryoku 2.x on CachyOS, over Noctalia on NixOS or Umbriel.
Ryoku owns the desktop and `~/.config/ryoku`, and Hallow places only what Ryoku's own mechanisms don't cover.
The cost is depending on Ryoku's commands and `user_edits`, and a Hub change to the Estate rice lasting until the next `./install` that changes it.

## Decision

[design/desktop.md](../design/desktop.md#desktop) holds how each kind of file reaches the machine, read from Ryoku 2.0.4's source.

- Each file goes in the way `ryoku owner` reports for its kind: a fork in `user_edits/`, `kitty/user.conf`, the Estate rice for seeds Ryoku hands over once, or a plain copy.
- The Estate rice adds Helix as your editor without replacing your Hub choices.
- Hallow never writes `hypr/user.lua` or `zsh/user.zsh`.

## Options considered

- **Ryoku on CachyOS (chosen):** Ryoku's look, apps and Hub, on the system Ryoku is made for.
- **Staying on NixOS, with Noctalia or with Ryoku:** Noctalia meant keeping Hallow's own keybindings, bar and lock screen, which the maintainer doesn't want to work in; Ryoku's `user_edits` skips Home Manager's symlinks, and its seeds fought Home Manager on every switch.
- **Umbriel:** its open gaming bugs are where `gaming` lives.

## Consequences

- `./install` applies the look only from inside a Ryoku session, and says so when run outside one.
- A change to how Ryoku treats a file Hallow places, or to a command Hallow calls, needs this record revisited; `ryoku update` is tried on `dev-laptop` first.

## History

- 2026-12-18: first recorded, from [ADR-0018](https://github.com/vixygrey/hallow/blob/19a098a90da6614dac76b2b60c8a5886fb422e0a/docs/decisions/0018-noctalia-on-hyprland.md) (#333).
- 2026-12-19: moved from ADR-0018 to this topic file, with its detail in [design.md](../design/README.md).
- 2026-12-20: rewritten in #347 for Ryoku 2.x on CachyOS; [the last text](https://github.com/vixygrey/hallow/blob/80fe14c6135f6a9ef5ca665e030606ab97d5611a/docs/decisions/desktop.md).
- 2026-12-21: trimmed to Muniment's limits with the same decision: Noctalia and Ryoku on NixOS become one option, and the check before adding a file is `ryoku owner` in the first rule (#359); [the last text](https://github.com/vixygrey/hallow/blob/bd78fe134bd8e7ab79654b96c29aa088e9825ffd/docs/decisions/desktop.md).
- 2026-12-27: the NixOS hosts' Noctalia goes from the decision, because no machine runs NixOS and the flake is gone (#374); [the old text](https://github.com/vixygrey/hallow/blob/c17fb34d037d3f3b4bfbd61a25fba2083bf6c482/docs/decisions/desktop.md).
