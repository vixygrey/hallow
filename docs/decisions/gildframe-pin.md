---
status: accepted
area: theme
scope: repo
---

# The Gildframe pin

`theme/gildframe.rev` moves only through reviewed pull requests, which a workflow opens twice a week with an unsigned commit, over moving it by hand or a signing App.
The palette check follows Gildframe without anyone remembering to update it.
The cost is that `main` doesn't require signed commits.

## Decision

[design/gildframe-pin.md](../design/gildframe-pin.md#gildframe-pin) holds the update workflow, and the setting it needs.
People still sign their own commits, and the maintainer checks for unsigned ones in review.

## Options considered

- **A reviewed pin with a workflow (chosen):** reviewed updates, opened automatically.
- **Moving the pin by hand:** the palette check falls behind Gildframe until someone remembers.
- **A GitHub App, or a key in a secret, to sign updates:** one more thing to own and keep secrets for, or a key that can sign for the repository sitting in CI.

## Consequences

Each pin update takes one extra click to start CI.

## History

- 2026-12-15: first recorded, from [ADR-0012](https://github.com/vixygrey/hallow/blob/19a098a90da6614dac76b2b60c8a5886fb422e0a/docs/decisions/0012-committed-flake-lock.md) (#208).
- 2026-12-18: decided as ADR-0019; [its last text](https://github.com/vixygrey/hallow/blob/19a098a90da6614dac76b2b60c8a5886fb422e0a/docs/decisions/0019-unsigned-lock-updates.md).
- 2026-12-19: moved from ADR-0012 and ADR-0019 to this topic file, with its detail in [design.md](../design/README.md).
- 2026-12-27: renamed from flake-lock and rewritten for the Gildframe pin alone, because no machine runs NixOS and the flake is gone (#374); [the old text](https://github.com/vixygrey/hallow/blob/c17fb34d037d3f3b4bfbd61a25fba2083bf6c482/docs/decisions/flake-lock.md).
