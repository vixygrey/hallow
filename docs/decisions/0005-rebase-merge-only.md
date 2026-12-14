# ADR-0005: Pull requests merge with rebase-merge only, and every commit is atomic

**Status:** Superseded by [ADR-0007](0007-land-workflow.md)
**Date:** 2026-12-14, in UTC
**Refs:** [#153](https://github.com/vixygrey/hallow/issues/153)

## Context

Squash merges turn a pull request's commits into one, so `main` loses the separate steps, and bisecting finds only the whole pull request.
Merge commits keep the steps but make history branch, and the commits between may not build.
Hallow chose atomic commits and rebase-merge only on 2026-12-11 (#153).
This record writes down that decision; it changes nothing.

## Decision

- Each commit is one logical change that builds and passes `./scripts/verify` on its own.
- Pull requests merge with GitHub's "Rebase and merge" once CI passes: no squash merges and no merge commits.
- Branches are tidied before merging: fixes are folded into the commit they fix, with no "wip" or "address review" commits.
- CI's `commits` job runs `./scripts/verify` on every commit of a pull request with more than one, oldest first.

## Consequences

`main` is linear, and every commit on it is one its author wrote and verified, so bisecting always works.
A rebase-merge gives each commit a new id on `main`, so a branch stacked on a merged one has to be rebased.
Tidying history before merging is work the author does by hand, and the `commits` job makes CI slower for multi-commit pull requests.

## Alternatives considered

- **Squash merges:** each pull request is one commit, but `main` loses its separate steps.
- **Merge commits:** keeps branch history exactly, but history branches and intermediate commits may not build.
