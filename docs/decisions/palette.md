---
status: accepted
area: theme
scope: repo
---

# The palette

`theme/palette.json` is Gildframe's output for `estate.kdl`, committed and checked in CI by building Gildframe from source at the commit `theme/gildframe.rev` pins, over a hand-kept copy.
A colour changes in one place, and CI says when Hallow's copy is behind.
The cost is about a minute of Rust compilation on every CI run that misses the cache, until Gildframe publishes releases.

## Decision

[design/palette.md](../design/palette.md#palette) holds how the file is generated, the pin, and the check.

## Options considered

- **Generate and check in CI (chosen):** drift is caught.
- **Commit and check by hand:** drift goes unnoticed.
- **Install Gildframe on the hosts, or pin it in the flake input alone:** a tool on every machine for a check only CI runs, or a check that goes with the flake at the cut-over in #347.

## Consequences

A change to `estate.kdl` fails Hallow's CI until `palette.json` is regenerated, once an update of the pin brings it.

## History

- 2026-12-15: first recorded, from [ADR-0009](https://github.com/vixygrey/hallow/blob/19a098a90da6614dac76b2b60c8a5886fb422e0a/docs/decisions/0009-palette-from-gildframe.md) (#284).
- 2026-12-19: moved from ADR-0009 to this topic file, with its detail in [design.md](../design/README.md).
- 2026-12-20: rewritten in #347 to pin Gildframe in `theme/gildframe.rev` and check it without Nix; [the last text](https://github.com/vixygrey/hallow/blob/ca32b87ca6df75129406df0b0ce005ffeed0835a/docs/decisions/palette.md).
- 2026-12-21: the hosts and the flake input become one option, so the record lists three (#359); [the last text](https://github.com/vixygrey/hallow/blob/bd78fe134bd8e7ab79654b96c29aa088e9825ffd/docs/decisions/palette.md).
