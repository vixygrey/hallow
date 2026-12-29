---
status: accepted
area: sandbox
scope: repo
---

# The sandbox

Untrusted builds run in Hallow's `sandbox`, which shows only the project and guards git's metadata, while coding agents run in their own sandboxes, set in system-wide files Hallow places, over wrapping every agent.
A poisoned build finds none of your keys, and agents keep their sign-ins and settings.
The cost is protection that differs by vendor.

## Decision

[design/sandbox.md](../design/sandbox.md#sandbox) holds `sandbox`'s allowlist, protected metadata, report, homes and `--socket`, and each agent's settings.

- Each agent's sandbox is set in its managed settings file, which your settings and a repository's can't loosen: Claude Code's `/etc/claude-code/managed-settings.json`, Codex's `/etc/codex/requirements.toml` and Copilot CLI's `/etc/github-copilot/managed-settings.json`.
- Each agent refuses to run commands when its sandbox can't start, never reruns one outside it, and hides the secrets `sandbox` hides.
- OMP has no sandbox of its own, and a repository's settings outrank yours, so `omp` stays in Hallow's.
- On CachyOS, `sandbox` and the `omp` wrappers are root-owned files in `/usr/local/bin`.

## Options considered

- **Hallow's sandbox for builds and OMP, the agents' own for the rest (chosen).**
- **Every agent wrapped in Hallow's sandbox:** the strongest, with a sign-in per project, settings that don't save, and config work for every new agent.
- **No sandbox:** no protection for your keys that doesn't depend on a vendor.

## Consequences

- Git run outside while the sandbox is running can still run something planted; the report comes at the end.
- A change to an agent's sandbox settings or its managed file needs this record revisited.

## History

- 2026-12-15: first recorded, from [ADR-0010](https://github.com/vixygrey/hallow/blob/19a098a90da6614dac76b2b60c8a5886fb422e0a/docs/decisions/0010-sandbox.md) (#286).
- 2026-12-16: decided as ADR-0013; [its last text](https://github.com/vixygrey/hallow/blob/19a098a90da6614dac76b2b60c8a5886fb422e0a/docs/decisions/0013-sandbox-metadata-homes-sockets.md).
- 2026-12-17: decided as ADR-0015 (git alone, which removed jj from the sandbox); [its last text](https://github.com/vixygrey/hallow/blob/19a098a90da6614dac76b2b60c8a5886fb422e0a/docs/decisions/0015-git-alone.md).
- 2026-12-19: moved from ADR-0010, ADR-0013 and ADR-0015 to this topic file, with its detail in [design.md](../design/README.md).
- 2026-12-20: extended in #347 for CachyOS: where `sandbox` and the `omp` wrappers live, the vault and pip; [the last text](https://github.com/vixygrey/hallow/blob/315085087cb26c24a8ee14671096da37c8db22f4/docs/decisions/sandbox.md).
- 2026-12-28: the vault and pip clauses go with Ryoku, since CachyOS's edition has no vault and its Python already refuses pip beside pacman's packages (#375); [the old text](https://github.com/vixygrey/hallow/blob/fb36dcebc9b616d78ad5f67b8bcb8919c16261c2/docs/decisions/sandbox.md).
- 2026-12-29: rewritten so coding agents with a sandbox of their own run in it, and only builds and OMP in Hallow's (#376); [the old text](https://github.com/vixygrey/hallow/blob/db7114f82cb5e4a4382125976d855f2e0e66e131/docs/decisions/sandbox.md).
