---
status: accepted
area: packages
scope: repo
---

# Package sources

Every package Hallow installs comes from the first source that has it: the Arch repositories, CachyOS's, a reviewed AUR list, or Hallow's own PKGBUILD pinned by sha256, over any AUR package or a download script.
Nothing is built from a script one person can change unseen.
The cost is PKGBUILDs to keep, and unreviewed updates to listed AUR packages.

## Decision

[design/package-sources.md](../design/package-sources.md#package-sources) holds the lists, the review rules, and what CI checks.

- An AUR name is listed only when neither repository has it, it is maintained, and its PKGBUILD is read in the pull request; its AUR dependencies are listed too.
- Hallow's PKGBUILDs download nothing while building, and build as the user.
- The installer never upgrades the system, and refuses to run with updates pending.
- CI's Packages workflow checks every list and PKGBUILD on change and weekly.

## Options considered

- **Repositories first, a reviewed AUR list, and pinned PKGBUILDs (chosen):** every source is reviewed.
- **Any AUR package:** an app could arrive built from a script one person controls, without review.
- **Official repositories only, or Hallow's own signed repository:** about 18 apps would go or need PKGBUILDs, or one more service and signing key to keep.

## Consequences

- Adding an app means choosing its source and saying why in the pull request.
- Hallow's PKGBUILDs update only when a pull request moves the pin, and each machine builds them itself.
- A package that leaves the repositories, or falls out of maintenance, fails the weekly run until it gets a new source.

## History

- 2026-12-19: first recorded, for the move to Ryoku on CachyOS, governing the CachyOS installer while [flake-lock](https://github.com/vixygrey/hallow/blob/c17fb34d037d3f3b4bfbd61a25fba2083bf6c482/docs/decisions/flake-lock.md) and [unfree-packages](https://github.com/vixygrey/hallow/blob/c17fb34d037d3f3b4bfbd61a25fba2083bf6c482/docs/decisions/unfree-packages.md) govern the flake until the cut-over retires it (#347).
- 2026-12-21: trimmed to Muniment's limits with the same decision, the detail moved to [design.md](../design/package-sources.md#package-sources), and the official-only and signed-repository options joined (#359); [the last text](https://github.com/vixygrey/hallow/blob/bd78fe134bd8e7ab79654b96c29aa088e9825ffd/docs/decisions/package-sources.md).
