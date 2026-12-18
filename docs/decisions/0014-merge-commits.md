# ADR-0014: Pull requests land as merge commits, and every commit is atomic

**Status:** Accepted, superseded in part by [ADR-0019](0019-unsigned-lock-updates.md) (signed commits on `main`)
**Date:** 2026-12-17, in UTC
**Refs:** [#320](https://github.com/vixygrey/hallow/issues/320), supersedes [ADR-0007](0007-land-workflow.md), [Quickening ADR-0022](https://github.com/vixygrey/quickening/blob/main/docs/decisions/0022-merge-commits.md)

## Context

[ADR-0007](0007-land-workflow.md) lands pull requests through Quickening's `Land` workflow, which pushes with a deploy key that bypasses every rule on `main`.
`land-check` has to verify each of those rules again, and each landing takes a manual start and an approval.
All of that pays for a linear history.

Quickening ADR-0022 retires the workflow across the estate in favor of GitHub's merge commit, which leaves the branch's commits, hashes, and signatures as they are.
Measured on 2026-12-17: signed commit `7f76837` in vixygrey/quickening#83 landed unchanged, under a merge commit that GitHub signed.

## Decision

- Each commit is one logical change that builds and passes `./scripts/verify` on its own.
- Pull requests land with GitHub's merge commit and its default message, from a branch that is up to date with `main`. It is the only merge method the repository allows.
- The ruleset on `main` requires pull requests, signed commits, and the CI checks, with no bypass actors and no linear-history rule, which would refuse merge commits.
- Branches are tidied before landing: fixes are folded into the commit they fix, with no "wip" or "address review" commits.
- CI's `commits` job refuses a pull request that contains a merge commit, then runs `./scripts/verify` on every commit of a pull request with more than one, oldest first.

## Consequences

Every commit on `main` keeps its hash and its author's signature, GitHub enforces every rule itself, and landing is one click.
A branch stacked on a landed one builds on the same commits, because landing keeps their ids.

- History on `main` isn't linear. `git log --first-parent` shows one line for each pull request, and `git bisect --first-parent` finds the pull request before the commit.
- `main` gains a commit signed by GitHub's key for each pull request.
- Tidying history before landing is still work the author does by hand, and the `commits` job still makes CI slower for multi-commit pull requests.

## Alternatives considered

- **Keep `Land`:** linear, but Quickening no longer maintains it, and the deploy key can put anything on `main`.
- **Squash merges:** signed, but by GitHub's key, and `main` loses the separate steps.
- **Rebase merges:** GitHub can't sign the commits it rewrites.
