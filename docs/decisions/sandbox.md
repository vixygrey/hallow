---
status: accepted
area: sandbox
scope: repo
---

# The sandbox

OMP and untrusted builds run in a bubblewrap sandbox that sees only the project and what it needs, guards git's metadata, and keeps a home per project, over a separate clone.
A tricked agent or poisoned build finds none of your keys, and can't plant git hooks unnoticed.
The cost is unsigned commits inside, and a sign-in per project.

## Decision

[design/sandbox.md](../design/sandbox.md#sandbox) holds the allowlist, the protected metadata, the report, the homes, OMP's shared settings, and `--socket`.

On CachyOS, `sandbox` and the `omp` wrappers are root-owned files in `/usr/local/bin`.

## Options considered

- **An allowlist sandbox with protected metadata (chosen):** the same files as the agent, and git's own files guarded.
- **A separate clone for the agent:** the strongest, but you no longer edit the same files, and each repository needs its own clone.
- **A denylist of known secrets:** any secret not on the list stays exposed.

## Consequences

Git run outside while the sandbox is running can still run something planted; the report comes at the end.

## History

- 2026-12-15: first recorded, from [ADR-0010](https://github.com/vixygrey/hallow/blob/19a098a90da6614dac76b2b60c8a5886fb422e0a/docs/decisions/0010-sandbox.md) (#286).
- 2026-12-16: decided as ADR-0013; [its last text](https://github.com/vixygrey/hallow/blob/19a098a90da6614dac76b2b60c8a5886fb422e0a/docs/decisions/0013-sandbox-metadata-homes-sockets.md).
- 2026-12-17: decided as ADR-0015 (git alone, which removed jj from the sandbox); [its last text](https://github.com/vixygrey/hallow/blob/19a098a90da6614dac76b2b60c8a5886fb422e0a/docs/decisions/0015-git-alone.md).
- 2026-12-19: moved from ADR-0010, ADR-0013 and ADR-0015 to this topic file, with its detail in [design.md](../design/README.md).
- 2026-12-20: extended in #347 for CachyOS: where `sandbox` and the `omp` wrappers live, the vault and pip; [the last text](https://github.com/vixygrey/hallow/blob/315085087cb26c24a8ee14671096da37c8db22f4/docs/decisions/sandbox.md).
- 2026-12-28: the vault and pip clauses go with Ryoku, since CachyOS's edition has no vault and its Python already refuses pip beside pacman's packages (#375); [the old text](https://github.com/vixygrey/hallow/blob/fb36dcebc9b616d78ad5f67b8bcb8919c16261c2/docs/decisions/sandbox.md).
