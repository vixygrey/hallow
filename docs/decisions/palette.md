---
status: accepted
date: 2026-12-15
area: theme
scope: repo
---

# The palette

`theme/palette.json` is Gildframe's output for `estate.kdl`, committed and checked in CI by building Gildframe from source, over a hand-kept copy.
A colour changes in one place, and CI says when Hallow's copy is behind.
The cost is about a minute of Rust compilation on every CI run, until Gildframe publishes releases.

## Decision

[design.md](../design.md#palette) holds how the file is generated, the flake input, and the check.

## Options considered

- **Generate and check in CI (chosen):** drift is caught.
- **Commit and check by hand:** drift goes unnoticed.
- **Install Gildframe on the hosts:** a tool on every machine for a check only CI runs.

## Consequences

A change to `estate.kdl` fails Hallow's CI until `palette.json` is regenerated, once a lock update brings it.

## History

- 2026-12-15: decided as ADR-0009; [its last text](https://github.com/vixygrey/hallow/blob/19a098a90da6614dac76b2b60c8a5886fb422e0a/docs/decisions/0009-palette-from-gildframe.md).
- 2026-12-19: moved from ADR-0009 to this topic file, with its detail in [design.md](../design.md).
