---
status: accepted
date: 2026-12-19
area: packages
scope: repo
---

# Package sources

Every package Hallow installs comes from the first of these that has it: the official Arch repositories, CachyOS's repositories, the AUR by name from a reviewed list, or a PKGBUILD of Hallow's own pinned to an upstream release by sha256, over taking any AUR package or a download script.
Where each package comes from is a deliberate, reviewed choice, and nothing Hallow installs is built from a script that one person can change unseen.
The cost is a PKGBUILD for Hallow to keep for each app the AUR keeps poorly, and AUR updates to listed packages that Hallow doesn't review.

## Decision

- Repository packages are listed one per line in `packages/<circle>.txt`, and installed with `pacman -S --needed`.
- The installer never upgrades the system: it refuses to run while `checkupdates` reports pending updates, so no install is a partial upgrade.
- AUR packages are installed only by name from `packages/aur/<circle>.txt`, each with a comment saying why, through `yay -S --aur --needed`.
- A name joins an AUR list only when the official and CachyOS repositories lack it, its AUR package is maintained and not flagged out of date, and its PKGBUILD is read in the pull request that adds it.
- An AUR package that a listed one depends on is listed too, in the same circle, so `yay` never pulls in an AUR package nobody read.
- Anything else gets `pkgbuilds/<name>/PKGBUILD`, pinned to an upstream release by sha256 and listed in `packages/pkgbuilds/<circle>.txt`.
  `makepkg` builds it as the user, never as root, and the installer rebuilds it whenever the installed version isn't the one the PKGBUILD builds.
- A PKGBUILD of Hallow's own downloads nothing during its build: every source it needs is in its `source` array, with a sha256.
- Nothing is installed by a download script, `curl | sh`, Flatpak, or Ryoku's download-only apps.
- An unfree package carries a comment in its list saying why it is there.
- CI's Packages workflow fails a repository name that neither the official repositories nor CachyOS's have, an AUR name that is missing, orphaned, flagged out of date, in the repositories, or depends on an unlisted AUR package, and a PKGBUILD that doesn't build, whose sha256 doesn't match, or that `namcap` finds errors in.
  It runs when a list or a PKGBUILD changes, and weekly.

## Options considered

- **Repositories first, a reviewed AUR list, and pinned PKGBUILDs (chosen):** every source is named and reviewed, and the thinly kept packages are Hallow's to pin.
- **Any AUR package:** an app could arrive built from a script that one person controls, without review.
- **Official repositories only:** about 18 of Hallow's apps would go, or every one of them would need a PKGBUILD.
- **Hallow's own signed package repository:** prebuilt packages, but one more service to host, and a signing key to keep.

## Consequences

- Adding an app means choosing its source and saying why in the pull request.
- An app whose AUR dependencies include an orphaned package needs a PKGBUILD of Hallow's own for each orphan, or stays out.
- A listed AUR package updates whenever `yay` finds a new version; `yay` shows the PKGBUILD's changes, but Hallow doesn't review them.
- Hallow's own PKGBUILDs update only when someone moves the pin, in a pull request CI builds.
  Each machine builds them itself, so a large one such as llama.cpp takes a while on the first run and after each pin moves.
- A package that leaves the repositories, or an AUR package that falls out of maintenance, fails the weekly run until it gets a new source.

## History

- 2026-12-19: decided in #347, for the move to Ryoku on CachyOS.
  It governs the CachyOS installer; [flake-lock](flake-lock.md) and [unfree-packages](unfree-packages.md) govern the flake until the cut-over retires it.
