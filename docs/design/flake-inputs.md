---
status: built
decisions: [flake-lock]
areas: []
---

# Flake inputs

The [flake-lock](../decisions/flake-lock.md) decision.

- **`flake.lock` is on `main`**, first the one `dev-laptop` booted with.
- **Inputs change only through a pull request** that changes `flake.lock`, made with `nix flake update` (or `nix flake update <input>`) on a branch.
  CI evaluates every host against it, and it lands like any other change (Muniment's [landing](https://github.com/vixygrey/muniment/blob/main/docs/decisions/landing.md)).
- **CI refuses an incomplete or stale lock:** `scripts/check-flake` passes `--no-update-lock-file`, so a lock missing an input, or not matching `flake.nix`, fails instead of being re-resolved for that run.
- **Machines don't update their own inputs.**
  `nh os switch` builds what `main`'s lock says, and `git pull --rebase` brings new locks.
  `nix flake update` and `ryoku update` on a machine would rewrite the tracked lock, and the next pull would conflict.
- **Install no longer locks inputs:** the clone brings the lock, so the first build has nothing to write, and README step 6's lock command goes.

## Lock updates

- `.github/workflows/flake-update.yml` runs at 05:00 America/Chicago on Sundays and Wednesdays, updates every input, and opens or updates one pull request from `build/flake-lock` with its built-in token.
- Its commit is unsigned, so `main`'s ruleset no longer requires signed commits. People still sign theirs (AGENTS.md).
- The maintainer closes and reopens that pull request to run CI, and merges it like any other.

- GitHub no longer refuses an unsigned commit on `main` from anyone; the maintainer, who alone merges, checks for one in review.
- Each lock update takes one extra click to start CI.
- The built-in token can open the pull request only while **Settings → Actions → General → Workflow permissions → Allow GitHub Actions to create and approve pull requests** is on; with it off, the workflow pushes `build/flake-lock` and then fails.
- This is Hallow's alone; other rooms in the estate keep their own rules.
