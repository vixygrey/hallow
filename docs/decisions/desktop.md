---
status: accepted
date: 2026-12-18
area: desktop
scope: repo
---

# The desktop

Hallow's desktop is Noctalia on Hyprland, from nixpkgs, configured entirely by Home Manager, with every colour from `palette.json`, over staying on Ryoku or running Umbriel.
Hallow owns every desktop file, with no second owner to undo a change.
The cost is that Hallow writes and keeps its own keybindings, rules, bar, and lock screen.

## Decision

[design.md](../design.md#desktop) holds the packages, the files Home Manager writes, the palette, login, and what leaves with Ryoku.

## Options considered

- **Noctalia on Hyprland (chosen):** native, packaged in nixpkgs and Home Manager, and one compositor on every host.
- **Stay on Ryoku:** a direction the maintainer doesn't want, with the `user_edits` indirection.
- **Umbriel:** its open gaming bugs are where `gaming` lives, and nixpkgs has no release.

## Consequences

A lock update that moves Noctalia is switched on `dev-laptop` first.

## History

- 2026-12-18: decided as ADR-0018; [its last text](https://github.com/vixygrey/hallow/blob/19a098a90da6614dac76b2b60c8a5886fb422e0a/docs/decisions/0018-noctalia-on-hyprland.md).
- 2026-12-19: moved from ADR-0018 to this topic file, with its detail in [design.md](../design.md).
