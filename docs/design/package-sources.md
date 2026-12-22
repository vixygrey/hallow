---
status: built
decisions: [package-sources]
areas: []
---

# Package sources

The [package-sources](../decisions/package-sources.md) decision, in full.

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
