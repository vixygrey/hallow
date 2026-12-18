# ADR-0016: flake.nix pins Ryoku to a commit

**Status:** Superseded by [ADR-0017](0017-follow-ryokus-rolling-main.md)
**Date:** 2026-12-17, in UTC
**Refs:** [#312](https://github.com/vixygrey/hallow/issues/312), amends [ADR-0012](0012-committed-flake-lock.md)

## Context

[ADR-0012](0012-committed-flake-lock.md) says machines don't update their own inputs, but only the README's warning stood behind it.
Ryoku's Hub has an **Update** button, which runs `ryoku update` on `~/nixos-config`: it locks the newest commit of the `ryoku` input as root, then builds and switches.
It could do that because `flake.nix` followed Ryoku's `main` branch.

Ryoku has no option that says its updates are managed elsewhere.
One was requested upstream on 2026-12-16, and has no reply yet.

How Ryoku's updater treats an input pinned to a commit:

- **1.0.7, the version `flake.lock` holds:** it has no check for a pin. Its source runs `nix flake update ryoku`, which can only lock the pinned commit again, then builds and switches.
  Tested on `dev-laptop` on 2026-12-17: after **Update**, `flake.nix` and `flake.lock` were unchanged, `flake.lock` was still owned by the user, and `/run/current-system` was the same system as before.
- **2.0.0 (`a75522c`):** it stops with "Ryoku is pinned to a commit" before it changes anything, and tells the Hub that it can't update.
  This is read from its source and not yet tested on a machine, because Hallow doesn't run 2.0.0 yet.

## Decision

- **`flake.nix` names the `ryoku` input by its full commit**, taken from Ryoku's `main`, its stable lane. The first is the commit `flake.lock` already held.
- **To update Ryoku, change that commit and run `nix flake update ryoku`**, in a pull request that changes both files. This amends ADR-0012, where `nix flake update` alone updated every input.
- The other inputs keep following their branches, and everything else in ADR-0012 stands.

## Consequences

- Ryoku's updater can't move a machine to a Ryoku that CI hasn't checked.
- On 1.0.7, **Update** still rebuilds and switches to whatever the clone holds, as root and without a preview, so the README still says not to use it.
- `nix flake update` no longer brings a newer Ryoku. The weekly lock update (#311) has to look for one and change the commit.
- From 2.0.0, Ryoku doesn't look for newer versions of a pinned input, so its update glyph no longer shows that one exists.
- `ryoku track`, which changes Ryoku's channel, rewrites `flake.nix` and so removes the pin. Nothing stops it but the README.

## Alternatives considered

- **Wait for an option in Ryoku:** the cleanest answer, but there is no date for it, and the button works until then.
- **Point `programs.ryoku.updateFlake` at a folder with no flake:** the updater would fail, but so would its check for updates, and Ryoku's repair advice would name a folder that can't be built.
- **Patch or replace Ryoku's updater:** against [ADR-0006](0006-ryoku-files-by-ryokus-own-mechanisms.md), and to be redone as Ryoku changes.
- **Pin every input to a commit:** the lock already does that, and only Ryoku ships an updater that rewrites it.
