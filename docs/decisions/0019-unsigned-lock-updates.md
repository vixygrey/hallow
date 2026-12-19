# ADR-0019: Lock updates are opened by a workflow and land unsigned

**Status:** Accepted
**Date:** 2026-12-18, in UTC
**Refs:** [#311](https://github.com/vixygrey/hallow/issues/311); [ADR-0012](0012-committed-flake-lock.md); supersedes in part [ADR-0014](0014-merge-commits.md), its signed-commits rule

## Context

[ADR-0012](0012-committed-flake-lock.md) lands input updates only through pull requests, so they need a routine.
A workflow's built-in token can't sign a commit, and GitHub doesn't start workflows on a pull request that token opens.
Signing would need a GitHub App or a signing key kept in a secret, which is more machinery than Hallow wants.

## Decision

- `.github/workflows/flake-update.yml` runs at 05:00 America/Chicago on Sundays and Wednesdays, updates every input, and opens or updates one pull request from `build/flake-lock` with its built-in token.
- Its commit is unsigned, so `main`'s ruleset no longer requires signed commits. People still sign theirs (AGENTS.md).
- The maintainer closes and reopens that pull request to run CI, and merges it like any other.

## Consequences

- GitHub no longer refuses an unsigned commit on `main` from anyone; the maintainer, who alone merges, checks for one in review.
- Each lock update takes one extra click to start CI.
- The built-in token can open the pull request only while **Settings → Actions → General → Workflow permissions → Allow GitHub Actions to create and approve pull requests** is on; with it off, the workflow pushes `build/flake-lock` and then fails.
  The same setting lets any workflow approve a pull request. The ruleset on `main` that [ADR-0014](0014-merge-commits.md) describes requires no approving review, so that approval counts for nothing today, but a review rule added later must account for it.
- This is Hallow's alone; other rooms in the estate keep their own rules.

## Alternatives considered

- **A GitHub App:** GitHub signs its commits and its pull requests start CI, but it's one more thing to create, own and keep secrets for.
- **A signing key in a secret:** signed commits, but a key that can sign for the repository sits in CI.
