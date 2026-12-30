---
status: accepted
area: theme
scope: repo
---

# The palette

`theme/palette.json` is Gildframe's output for `estate.kdl`, committed and checked in CI by the Gildframe release `theme/gildframe.release` pins, over a hand-kept copy.
A colour changes in one place, and CI says when Hallow's copy is behind.
The cost is that a colour reaches Hallow's check only once Gildframe releases it.

## Decision

[design/palette.md](../design/palette.md#palette) holds how the file is generated, the pin, and the check.

## Options considered

- **Check with a pinned release (chosen):** drift is caught, and the check downloads one binary and verifies its SHA-256.
- **Build Gildframe from source at a pinned commit:** a colour reaches the check without a release, but every run that misses the cache compiles Rust for about a minute.
- **Commit and check by hand:** drift goes unnoticed.

## Consequences

A change to `estate.kdl` fails Hallow's CI until `palette.json` is regenerated, once an update of the pin brings it.
The check runs on Linux, on x86-64 or arm64, the platforms Gildframe releases for.

## History

- 2026-12-15: first recorded, from [ADR-0009](https://github.com/vixygrey/hallow/blob/19a098a90da6614dac76b2b60c8a5886fb422e0a/docs/decisions/0009-palette-from-gildframe.md) (#284).
- 2026-12-19: moved from ADR-0009 to this topic file, with its detail in [design.md](../design/README.md).
- 2026-12-20: rewritten in #347 to pin Gildframe in `theme/gildframe.rev` and check it without Nix; [the last text](https://github.com/vixygrey/hallow/blob/ca32b87ca6df75129406df0b0ce005ffeed0835a/docs/decisions/palette.md).
- 2026-12-21: the hosts and the flake input become one option, so the record lists three (#359); [the last text](https://github.com/vixygrey/hallow/blob/bd78fe134bd8e7ab79654b96c29aa088e9825ffd/docs/decisions/palette.md).
- 2026-12-29: the check runs a pinned Gildframe release instead of building a pinned commit, because Gildframe publishes releases from v0.1.0 (#385); [the old text](https://github.com/vixygrey/hallow/blob/689fa2bc51b9b46bf3638156e2210c1ea9a654da/docs/decisions/palette.md).
