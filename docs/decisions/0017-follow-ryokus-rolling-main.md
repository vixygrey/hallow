# ADR-0017: Hallow follows Ryoku's rolling `main`, pinned to a commit tested before each move

**Status:** Accepted
**Date:** 2026-12-18, in UTC
**Refs:** [#329](https://github.com/vixygrey/hallow/issues/329), supersedes [ADR-0016](0016-pin-ryoku-to-a-commit.md), amends [ADR-0012](0012-committed-flake-lock.md)

## Context

[ADR-0016](0016-pin-ryoku-to-a-commit.md) pinned Ryoku to a commit "taken from Ryoku's `main`, its stable lane", so that Ryoku's own updater couldn't move a machine.
On 2026-12-17 Ryoku-on-NixOS moved to one rolling branch, `main`, which now carries Ryoku 2.0.0, "Hyperion".
A bot proposes upstream Ryoku's `unstable-dev` changes once they pass its Testing gate, and a maintainer merges them.
The 1.0.x line is archived as `main-old` and gets no more fixes.
Hallow's pin, `0a4387b` (1.0.7), is in `main`'s history.
The stable lane ADR-0016 relied on no longer exists.

Read from Ryoku's source at `463d2da` on 2026-12-18, and not yet tested on a machine:

- Ryoku's updater still refuses an input pinned to a commit: `ryoku update` stops with "Ryoku is pinned to a commit", and the Hub is told it can't update.
- `programs.ryoku.hyperionPackages.enable` defaults to `true`, so the Hyperion desktop, shell and Hub come from a second pinned source, Ryoku-dev/ryoku, built with its own nixpkgs (`nixos-unstable`).
- The options Hallow sets, and the Hub commands, folders and files [ADR-0006](0006-ryoku-files-by-ryokus-own-mechanisms.md) relies on, are still in that source.

## Decision

- **`flake.nix` names the `ryoku` input by a full commit of Ryoku-on-NixOS's rolling `main`.**
- **A move to a new commit lands in a pull request** that changes that commit and runs `nix flake update ryoku`, so `flake.nix` and `flake.lock` change together, as ADR-0016 required.
- **Before it merges, `nh os switch` with that commit has run on `dev-laptop`,** and the pull request says what was checked there: the switch, the Estate look, the Hub's **Update** button, and `ryoku doctor`.
  CI's `nix` job evaluates every host, but builds none, so only a machine shows that a new Ryoku works.
- **Hallow takes Ryoku's default desktop,** Hyperion, and leaves `hyperionPackages.enable` unset.
- The other inputs keep following their branches, and everything else in [ADR-0012](0012-committed-flake-lock.md) stands.

## Consequences

- Ryoku's updater can't move a machine, and Ryoku reaches a machine only through a commit someone has tested on `dev-laptop`.
- Ryoku's fixes, security fixes included, reach Hallow only when the pin moves. Nothing moves it until the weekly lock update (#311) proposes a new commit, and a person tests it.
- Each move can bring a lot of change at once, because `main` follows upstream's unstable branch after its Testing gate. The `dev-laptop` test is the gate, so a move costs a test on a machine.
- Ryoku doesn't look for newer versions of a pinned input, so its update glyph never shows that one exists.
- Hyperion's own nixpkgs, beside Hallow's nixos-26.11, makes each host's system larger. Ryoku's Cachix cache serves the builds of its `main`.
- `ryoku track`, which changes Ryoku's channel, rewrites `flake.nix` and so removes the pin. Nothing stops it but the README.

## Alternatives considered

- **Stay on 1.0.7:** nothing to test, but every host stays on a release that gets no more fixes.
- **Pin to `main-old`:** the same frozen release under another name.
- **Follow `main` without a pin:** Ryoku's updater would move machines to commits nobody had tested, against ADR-0012.
- **Turn Hyperion off** with `hyperionPackages.enable = false`: Ryoku's README and changelog describe Hyperion as the desktop of 2.0.0, so the other package set would be the less tested one.
