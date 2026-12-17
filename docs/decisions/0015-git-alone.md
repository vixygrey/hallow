# ADR-0015: Hallow uses git alone, and no host installs jj

**Status:** Accepted
**Date:** 2026-12-17, in UTC
**Refs:** [#323](https://github.com/vixygrey/hallow/issues/323), amends [ADR-0010](0010-sandbox.md) and [ADR-0013](0013-sandbox-metadata-homes-sockets.md), [Quickening ADR-0021](https://github.com/vixygrey/quickening/blob/main/docs/decisions/0021-git-alone.md)

## Context

AGENTS.md made Jujutsu (`jj`) the default version control tool, with git as the fallback.
The `developer` circle installed jj, jjui, their Estate sigils (configuration files), and `jj push`, which scanned outgoing commits for secrets because jj runs no git hooks.

The owner is dropping jj from the estate.
Quickening ADR-0021 made the change in the templates the rooms follow, and Hallow is the last room to make it.

Two accepted records cover jj:

- [ADR-0010](0010-sandbox.md) shows sandboxed commands `~/.config/jj`, read-only.
- [ADR-0013](0013-sandbox-metadata-homes-sockets.md) protects and reports changes to each repository's `.jj`, because jj run outside the sandbox could act on them. Its changes haven't landed yet.

## Decision

- git is the only version control tool in Hallow's workflow. AGENTS.md gives the git command for each step, the settings that sign commits and tags, and the command that installs the hooks, to run once in each clone.
- No host installs jj, jjui, or `jj push`, and Hallow ships no configuration for them.
- The push-time secret scan runs through git's installed `pre-push` hook.
- The sandbox no longer shows `~/.config/jj`, and it doesn't protect, record, or report `.jj`. Everything ADR-0010 and ADR-0013 say about git stands.
- Accepted decision records keep their text, because they are history.

## Consequences

There is one way to do each step, two fewer applications to theme, and less for the sandbox to find and compare.

- The secret scan depends on each clone having its hooks installed. A clone without them commits and pushes unscanned on your machine.
- If you install jj yourself, the sandbox doesn't guard it: sandboxed code could change what jj runs outside, as ADR-0013 describes, and nothing would report it.
- git signs each commit as it is made and again as it is rebased, so a signing key that asks for a touch or a passphrase asks more often than signing at push did.
- A clone that used jj keeps its `.jj/` folder until you delete it. Commits that only jj knows need a git branch first.
- A machine that had these applications keeps any `~/.config/jj/config.toml` you wrote.

## Alternatives considered

- **Keep jj installed, but out of the workflow:** nothing to remove, but the hosts would carry, and the sandbox would guard, a tool nobody uses.
- **Keep the sandbox's protection of `.jj`:** covers someone who installs jj later, but it is code to maintain and test for a tool Hallow doesn't ship.
