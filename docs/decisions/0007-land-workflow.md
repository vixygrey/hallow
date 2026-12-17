# ADR-0007: Pull requests land through the estate's Land workflow, and every commit is atomic

**Status:** Superseded by [ADR-0014](0014-merge-commits.md)
**Date:** 2026-12-14, in UTC
**Refs:** [#256](https://github.com/vixygrey/hallow/issues/256), supersedes [ADR-0005](0005-rebase-merge-only.md), [Quickening ADR-0020](https://github.com/vixygrey/quickening/blob/main/docs/decisions/0020-land-workflow.md)

## Context

[ADR-0005](0005-rebase-merge-only.md) lands pull requests with GitHub's "Rebase and merge", and AGENTS.md requires every commit to be signed with a key on its author's GitHub account.
The two can't both hold.
"Rebase and merge" rewrites each commit and can't sign the result: measured on 2026-12-14, signed commit `b910693` in vixygrey/briarcrypt landed through it as unsigned `0b66eca`.
"Squash and merge" signs with GitHub's key and lands one commit in place of the atomic ones, and a merge commit breaks linear history.

Quickening ADR-0020 gives every room in the estate one fix: a `Land` workflow that calls Quickening's reusable `Landing` workflow.

## Decision

- Each commit is one logical change that builds and passes `./scripts/verify` on its own.
- Pull requests land through `.github/workflows/land.yml`, which calls `vixygrey/quickening/.github/workflows/landing.yml` pinned to a Quickening release by commit SHA, with its version in a comment, never through GitHub's merge button.
  Its `check` job runs `quickening land-check <pull request>`, which refuses the pull request unless every rule on `main` holds for it; its `push` job, approved by the maintainer in the `land` environment, pushes the checked head commit to `main` as a fast-forward with the environment's `LAND_DEPLOY_KEY`.
- Dependabot watches `github-actions`, so it proposes each new Quickening release.
- The ruleset on `main` requires pull requests, signed commits, linear history, and the CI checks, with the deploy key as its only bypass actor.
- Branches are tidied before landing: fixes are folded into the commit they fix, with no "wip" or "address review" commits.
- CI's `commits` job runs `./scripts/verify` on every commit of a pull request with more than one, oldest first.

## Consequences

`main` is linear, and every commit on it keeps its hash and its author's signature, so bisecting always works and signed commits reach `main` signed.
A branch stacked on a landed one no longer needs rebasing for new commit ids, since landing keeps them.

- `land-check` stands in for every rule the deploy key bypasses, so it refuses any rule or setting it can't verify, and a new rule on `main` blocks landing until `land-check` verifies it.
- Anyone who can approve the `push` job, or add a deploy key, can still put a commit on `main`; both stay with the maintainer.
- Landing takes a manual start and an approval, where the merge button took one click.
- The pull request that adds `land.yml` can't land through it, because a manually started workflow runs only once it is on `main`.
  It lands by one fast-forward push of its signed commit, with a bypass held only for that push and removed after it.
- Tidying history before landing is still work the author does by hand, and the `commits` job still makes CI slower for multi-commit pull requests.

## Alternatives considered

- **Keep "Rebase and merge" and drop the signing rule:** least work, but no commit on `main` would be verifiably the author's.
- **Squash merges:** signed, but by GitHub's key, and `main` loses the separate steps.
- **Merge commits:** keeps branch history exactly, but history branches and intermediate commits may not build.
