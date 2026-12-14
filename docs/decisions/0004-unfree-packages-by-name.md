# ADR-0004: Unfree packages are allowed only by name, through hallow.unfree

**Status:** Accepted
**Date:** 2026-12-14, in UTC
**Refs:** [#204](https://github.com/vixygrey/hallow/issues/204)

## Context

nixpkgs refuses unfree packages unless the configuration allows them.
`nixpkgs.config.allowUnfree = true` allows every unfree package, so one could arrive as a dependency or a typo without anyone choosing it.
Hallow needs a few: Steam in the gaming module and Obsidian in the desktop circle.
The flake added `hallow.unfree` for this (#204, 2026-12-13).
This record writes down that decision; it changes nothing.

## Decision

- `modules/common.nix` declares `hallow.unfree`, a list of package names, and allows exactly those through `nixpkgs.config.allowUnfreePredicate`.
- Each module that needs an unfree package adds its name to `hallow.unfree`, next to the package, with a comment saying why.
- Nothing sets `allowUnfree = true`.

## Consequences

Every unfree package on a host is named in the module that needs it, so a review sees each one.
A package whose unfree dependencies have other names needs each of those named too, which evaluation reports by name.
Removing a module removes its unfree allowances with it.

## Alternatives considered

- **`allowUnfree = true`:** no list to keep, but unfree packages can arrive unchosen.
- **One central list:** one place to look, but it drifts from the modules that need each entry.
