---
status: accepted
date: 2026-12-14
area: packages
scope: repo
---

# Unfree packages

Unfree packages are allowed only by name, through `hallow.unfree`, over `allowUnfree = true`.
Each unfree package is a deliberate, reviewed choice, with its reason beside it.
The cost is a list entry and a comment for every unfree package.

## Decision

- `modules/common.nix` declares `hallow.unfree`, a list of package names, and allows exactly those through `nixpkgs.config.allowUnfreePredicate`.
- Each module that needs an unfree package adds its name to `hallow.unfree`, next to the package, with a comment saying why.
- Nothing sets `allowUnfree = true`.

## Options considered

- **Allow by name (chosen):** nothing unfree arrives unnoticed.
- **`allowUnfree = true`:** any unfree package could arrive in a dependency without review.

## Consequences

Adding an unfree package to a module fails evaluation until its name is in `hallow.unfree`.

## History

- 2026-12-14: decided as ADR-0004; [its last text](https://github.com/vixygrey/hallow/blob/19a098a90da6614dac76b2b60c8a5886fb422e0a/docs/decisions/0004-unfree-packages-by-name.md).
- 2026-12-19: moved from ADR-0004 to this topic file, with its detail in [design.md](../design.md).
