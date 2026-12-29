---
status: accepted
area: desktop
scope: repo
---

# The desktop

Hallow's desktop is CachyOS's Hyprland and Noctalia edition, with Umbriel and Luciole, over Ryoku or a desktop of Hallow's own.
Umbriel is the dev hosts' default session and Hyprland is `gaming`'s, and Hallow places only its changes over the edition's defaults.
The cost is merging CachyOS's updated defaults by hand, and a young compositor on the dev hosts.

## Decision

[design/desktop.md](../design/desktop.md#desktop) holds how each file reaches the machine.

- Hallow adds a managed line to a file the edition or Zen places in your home (`hyprland.lua`, `kitty.conf`, `~/.zshrc`, Zen's `userChrome.css`) and owns the file it loads; `./install` names a changed `/etc/skel` file and leaves the merge to you.
- Hallow owns `~/.config/umbriel/config.toml`, which includes Umbriel's packaged config and starts Noctalia, and `~/.config/noctalia/hallow.toml`.
- Noctalia's templates paint the desktop's apps from the Estate palette; Hallow's sigils paint the terminal tools.
- Each host's default session is in `hosts/<host>.conf`, written to the greeter's `greeter.toml`; `gaming` keeps Hyprland, away from Umbriel's open gaming bugs.
- The greeter offers `Hyprland (uwsm-managed)` and `Umbriel`; `./install` keeps out the plain `hyprland` session, which lacks the user manager's environment.

## Options considered

- **The edition with the Noctalia suite (chosen).**
- **Ryoku 2.x on CachyOS:** tried on `dev-laptop` in #347; the maintainer doesn't want it.
- **A desktop of Hallow's own on Noctalia:** keybindings, bar and lock screen the maintainer doesn't want to keep.

## Consequences

- A change to how CachyOS's edition, Noctalia or Umbriel load a file Hallow places needs this record revisited; a CachyOS update is tried on `dev-laptop` first.

## History

- 2026-12-18: first recorded, from [ADR-0018](https://github.com/vixygrey/hallow/blob/19a098a90da6614dac76b2b60c8a5886fb422e0a/docs/decisions/0018-noctalia-on-hyprland.md) (#333).
- 2026-12-19: moved from ADR-0018 to this topic file, with its detail in [design.md](../design/README.md).
- 2026-12-20: rewritten in #347 for Ryoku 2.x on CachyOS; [the last text](https://github.com/vixygrey/hallow/blob/80fe14c6135f6a9ef5ca665e030606ab97d5611a/docs/decisions/desktop.md).
- 2026-12-21: trimmed to Muniment's limits with the same decision: Noctalia and Ryoku on NixOS become one option, and the check before adding a file is `ryoku owner` in the first rule (#359); [the last text](https://github.com/vixygrey/hallow/blob/bd78fe134bd8e7ab79654b96c29aa088e9825ffd/docs/decisions/desktop.md).
- 2026-12-27: the NixOS hosts' Noctalia goes from the decision, because no machine runs NixOS and the flake is gone (#374); [the old text](https://github.com/vixygrey/hallow/blob/c17fb34d037d3f3b4bfbd61a25fba2083bf6c482/docs/decisions/desktop.md).
- 2026-12-28: rewritten for CachyOS's Hyprland and Noctalia edition, in place of Ryoku (#375); [the old text](https://github.com/vixygrey/hallow/blob/fb36dcebc9b616d78ad5f67b8bcb8919c16261c2/docs/decisions/desktop.md).
- 2026-12-29: the first rule names Zen's `userChrome.css`, which imports Hallow's Estate stylesheets (#386); [the old text](https://github.com/vixygrey/hallow/blob/f3dd65201b6cea461909cabeef4993dc0a30f893/docs/decisions/desktop.md).
