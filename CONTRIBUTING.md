# Contributing to Hallow

Thank you for helping.
This page is the short version for people; [AGENTS.md](AGENTS.md) has the full rules, which apply to people and agents alike.

## Before you start

- Read the [README](README.md), then the decision records in [docs/decisions/](docs/decisions/): they say why Hallow works the way it does.
- Every change starts with an issue. Use the form that fits: **Grievance** (bug report), **Petition** (feature request), or **Writ** (planned work).
- Report security problems privately, through [private vulnerability reporting](https://github.com/vixygrey/hallow/security/advisories/new), never in a public issue. [SECURITY.md](SECURITY.md) says what's in scope and what to expect.

## Making a change

1. Agree on the approach in the issue when the change involves a design choice.
2. Branch from the latest `main` as `<type>/<issue-number>-<short-slug>`, for example `feat/229-herdr`.
3. Make atomic [Conventional Commits](https://www.conventionalcommits.org/en/v1.0.0/), each signed and with a `Refs: #N` footer. AGENTS.md gives the command for each step, and the hooks to install first.
4. Run `./scripts/verify` on every commit, and open a pull request that closes the issue.
5. Once every required check passes on a branch that is up to date with `main`, the maintainer lands it with a merge commit.
   Your commits land unchanged, with your signatures, and GitHub signs the merge commit.
   Keep the branch current by rebasing it, never by merging `main` into it.

Preview a change to a host with `nh os switch`, which shows what will change before it switches.

To try a branch on an installed machine, put its commits on top of your own `main`, never check the branch out.
Your machine's `hardware-configuration.nix` lives only in your local commit from README step 6; a branch has the placeholder, and switching to it would point the machine at disks it doesn't have (#301):

```sh
cd ~/nixos-config
git fetch origin
git switch -c try-branch main
git cherry-pick main..origin/<branch>   # the branch's commits, onto yours
nh os switch --ask
git switch main && git branch -D try-branch   # afterwards; switch again to go back
```

User-facing text follows the voice and vocabulary in [CONVENTIONS.md](CONVENTIONS.md).
A change to a design decision starts with a new decision record, never an edit to an accepted one.
