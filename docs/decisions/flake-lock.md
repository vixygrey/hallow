---
status: accepted
area: flake
scope: repo
---

# Flake inputs

`flake.lock` is committed, inputs change only through reviewed pull requests, and a workflow opens those twice a week with an unsigned commit, over machines updating their own inputs or a signing App.
Every machine builds what `main` says, and updates arrive without anyone remembering them.
The cost is that `main` no longer requires signed commits.

## Decision

[design/flake-inputs.md](../design/flake-inputs.md#flake-inputs) holds the lock rules, the update workflow, and the setting it needs.
People still sign their own commits, and the maintainer checks for unsigned ones in review.

## Options considered

- **A committed lock with a workflow (chosen):** reviewed updates, opened automatically.
- **A GitHub App to sign updates:** one more thing to create, own, and keep secrets for.
- **A signing key in a secret:** a key that can sign for the repository sits in CI.

## Consequences

Each lock update takes one extra click to start CI.

## History

- 2026-12-15: first recorded, from [ADR-0012](https://github.com/vixygrey/hallow/blob/19a098a90da6614dac76b2b60c8a5886fb422e0a/docs/decisions/0012-committed-flake-lock.md) (#208).
- 2026-12-18: decided as ADR-0019; [its last text](https://github.com/vixygrey/hallow/blob/19a098a90da6614dac76b2b60c8a5886fb422e0a/docs/decisions/0019-unsigned-lock-updates.md).
- 2026-12-19: moved from ADR-0012 and ADR-0019 to this topic file, with its detail in [design.md](../design/README.md).
