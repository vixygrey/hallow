# ADR-0012: flake.lock is committed, and input updates land as reviewed changes

**Status:** Accepted, amended by [ADR-0017](0017-follow-ryokus-rolling-main.md), which supersedes [ADR-0016](0016-pin-ryoku-to-a-commit.md)
**Date:** 2026-12-15, in UTC
**Refs:** [#208](https://github.com/vixygrey/hallow/issues/208); [ADR-0007](0007-land-workflow.md), [ADR-0009](0009-palette-from-gildframe.md)

## Context

Hallow had no `flake.lock` on `main`.
CI evaluated every host against whatever its inputs' branches held that day: nixpkgs 26.11, Home Manager 26.11, Ryoku's `main`, the Zen flake, nixos-hardware, the CachyOS kernel flake and Gildframe.
A change upstream could change CI's result between two runs of the same commit, and no one reviewed it.

Each machine locked its own inputs at install (README step 6), kept the lock in a local commit, and updated it with `nix flake update` or `ryoku update`.
So two machines on the same `main` could run different inputs, and what CI checked was neither.

#208 asked to commit the lock from a build that booted.
`dev-laptop` booted Hallow on 2026-12-15.

## Decision

- **`flake.lock` is on `main`**, first the one `dev-laptop` booted with.
- **Inputs change only through a pull request** that changes `flake.lock`, made with `nix flake update` (or `nix flake update <input>`) on a branch.
  CI evaluates every host against it, and it lands like any other change ([ADR-0007](0007-land-workflow.md)).
- **CI refuses an incomplete or stale lock:** `scripts/check-flake` passes `--no-update-lock-file`, so a lock missing an input, or not matching `flake.nix`, fails instead of being re-resolved for that run.
- **Machines don't update their own inputs.**
  `nh os switch` builds what `main`'s lock says, and `git pull --rebase` brings new locks.
  `nix flake update` and `ryoku update` on a machine would rewrite the tracked lock, and the next pull would conflict.
- **Install no longer locks inputs:** the clone brings the lock, so the first build has nothing to write, and README step 6's lock command goes.

## Consequences

- Every machine on the same commit builds the same inputs, and CI checked exactly those.
- Updates are slower: nothing new arrives until someone opens and lands a lock update.
  A scheduled workflow opening that pull request weekly is a follow-up.
- Ryoku's own updater (`ryoku update`) is no longer how Ryoku moves forward on a Hallow machine; Ryoku updates arrive in lock updates.
- Gildframe is pinned too, so a change to `estate.kdl` reaches Hallow's palette check only when a lock update takes it ([ADR-0009](0009-palette-from-gildframe.md) anticipated this).
- A fork that wants its own input versions keeps its lock changes in its own commits, as before.

## Alternatives considered

- **Keep locks local, as before:** each machine picks its own moment to update, but CI checks something no machine runs.
- **Commit the lock, and let machines update locally too:** both, but every local update becomes a conflict at the next pull, and machines drift from what CI checked.
- **`--no-write-lock-file` in CI, as #208 first said:** it uses the lock, but quietly re-resolves an input the lock lacks, so an incomplete lock would pass.
