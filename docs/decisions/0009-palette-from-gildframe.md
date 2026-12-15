# ADR-0009: theme/palette.json is Gildframe's output for estate.kdl, and CI builds Gildframe from source to check it

**Status:** Accepted
**Date:** 2026-12-15, in UTC
**Refs:** [#284](https://github.com/vixygrey/hallow/issues/284); [Gildframe ADR-0002](https://github.com/vixygrey/gildframe/blob/main/docs/decisions/0002-one-estate-palette.md), [Gildframe ADR-0011](https://github.com/vixygrey/gildframe/blob/main/docs/decisions/0011-paint-and-json.md)

## Context

Hallow's `theme/palette.json` was a hand-kept copy of the Estate palette: 17 colours, with `scripts/check-palette` allowing seven more as named exceptions (pure white and black, and five dark tints for OMP).
Gildframe's ADR-0002 makes its `palettes/estate.kdl` the single Estate palette, holding all 27 colours, and says each room commits Gildframe's output with a check that fails when it drifts.
Gildframe's ADR-0011 gives that output for Hallow: `gildframe paint json` prints Hallow's shape, keeping its keys (`bg`, `fg`, `panel_soft` and the rest), and `--check FILE` exits 1 when a committed file differs.

Gildframe has no releases yet ([vixygrey/gildframe#23](https://github.com/vixygrey/gildframe/issues/23)), so there is no binary to download.
Gildframe needs Rust 1.100; NixOS 26.11's default Rust is 1.99, and it also packages 1.100.1 as `rustPackages_1_100`.

## Decision

- **`theme/palette.json` is generated**, by `gildframe paint json`, and committed. It is never edited by hand; a colour changes in `estate.kdl` first.
- **Gildframe is a flake input** (`flake = false`, since it isn't a flake), built from source as the flake's `packages.x86_64-linux.gildframe` with `rustPackages_1_100`. It isn't installed on any host: it is a check, not an app.
- **`scripts/check-flake` builds it and runs `gildframe paint json --check theme/palette.json`**, so CI's `nix` job fails when the committed file drifts from `estate.kdl`.
- **`scripts/check-palette` loses its exception list**: white, black and the five tints are palette colours now.
- The input follows Gildframe's `main`, like every other input, until `flake.lock` is committed (#208); from then the lock pins it.

## Consequences

- One place to change an Estate colour, and Hallow's CI says when Hallow's copy is behind.
- Until #208 commits the lock, a change to `estate.kdl` on Gildframe's `main` fails Hallow's next CI run until `palette.json` is regenerated; that is the drift check doing its job, but it can arrive unannounced.
- CI's `nix` job now builds Gildframe, about a minute of Rust compilation, on every run.
- The palette gains ten keys Hallow's modules don't use yet (`wine`, `ink`, `crimson`, `white`, `black` and the five tints); the 17 keys they use keep their names and values.
- This is the one tool Hallow builds from a branch rather than a release pinned by sha256; when Gildframe publishes releases (#23), a pinned release can replace the source build.

## Alternatives considered

- **Commit the file and check it by hand until Gildframe has releases:** no CI cost, but drift goes unnoticed, which is what ADR-0002 is for.
- **Install Gildframe on the hosts:** makes `gildframe` available at the desk, but adds a tool to every machine to serve a check that only CI and contributors run.
- **Build with nixpkgs' default Rust:** simpler, but 26.11's default (1.99) is older than Gildframe's minimum (1.100).
