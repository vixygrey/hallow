---
status: built
decisions: [gildframe-pin]
areas: []
---

# Gildframe pin

The [gildframe-pin](../decisions/gildframe-pin.md) decision.

- **`theme/gildframe.rev` is on `main`**, and names the Gildframe commit `./scripts/check-gildframe` builds to check `theme/palette.json` ([palette](palette.md)).
- **It moves only through a pull request** that changes it, and lands like any other change (Muniment's [landing](https://github.com/vixygrey/muniment/blob/main/docs/decisions/landing.md)).
- `.github/workflows/gildframe-pin.yml` runs at 05:00 America/Chicago on Sundays and Wednesdays.
  `scripts/update-gildframe` moves the pin to the newest commit on Gildframe's `main`, and the workflow opens or updates one pull request from `build/gildframe-pin` with its built-in token; when the pin is already current, it opens none.
- Its commit is unsigned, so `main`'s ruleset doesn't require signed commits. People still sign theirs (AGENTS.md).
- The maintainer closes and reopens that pull request to run CI, and merges it like any other.
  When CI's `palette` job fails on it, Gildframe's `estate.kdl` changed, and `theme/palette.json` is generated again at the new commit on the same branch.

## What it costs

- GitHub doesn't refuse an unsigned commit on `main` from anyone; the maintainer, who alone merges, checks for one in review.
- Each pin update takes one extra click to start CI.
- The built-in token can open the pull request only while **Settings → Actions → General → Workflow permissions → Allow GitHub Actions to create and approve pull requests** is on; with it off, the workflow pushes `build/gildframe-pin` and then fails.
- This is Hallow's alone; other rooms in the estate keep their own rules.
