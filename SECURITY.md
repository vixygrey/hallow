# Security policy

## Status and supported versions

Hallow has no releases: `./install` sets a machine up from whatever `main` holds when it is cloned or pulled.
Only the latest `main` receives security fixes, so pull and run `./install` to pick one up.

## Reporting a vulnerability

Report vulnerabilities privately, through GitHub's [private vulnerability reporting](https://github.com/vixygrey/hallow/security/advisories/new).
Do not open a public issue, pull request, or discussion for a suspected vulnerability.

A useful report says what the problem is, which commit it affects, which host and circles it needs, how to reproduce it, and what an attacker gains.
If an AI tool helped you find or write it up, confirm the problem yourself first and include a working reproduction.

## What to expect

Hallow is maintained by one person, so these are targets, not guarantees:

- an acknowledgement within 7 days;
- a fix prepared privately, landed on `main`, then published as a GitHub security advisory that credits you unless you prefer otherwise.

If you hear nothing after 7 days, follow up on the advisory.

## Scope

Hallow's installer runs with sudo, and decides what every host installs, starts, and exposes.
In scope is anything that breaks the promises it makes about that power:

- a pinned download that can change without its pin changing: Hallow's PKGBUILDs in `pkgbuilds/`, pinned by sha256, and the `ai` circle's models, pinned to a Hugging Face revision;
- a service that listens beyond the machine itself, such as llama.cpp, which promises `127.0.0.1:8080` only;
- Hallow writing or reading your accounts, vaults, cloud credentials, or keys, which stay your own work;
- the gitleaks hooks in `.pre-commit-config.yaml` passing a secret they should have stopped, in a clone where they are installed;
- a sigil (configuration file) or circle (group of applications) that weakens a security default of CachyOS, Hyprland, Noctalia, Umbriel, or an application without saying so beside it;
- a workflow in `.github/workflows/` that leaks a secret, or puts a commit on `main` without the checks and approval it promises.

Out of scope: vulnerabilities in CachyOS, Arch Linux, Hyprland, Noctalia, Umbriel, Quickening, or the applications and packages Hallow installs, which go to their own projects; and anything that needs root on the machine or control of your GitHub account already.

## Dependencies

Packages come from the first source that has them: the Arch repositories, CachyOS's, a reviewed list of AUR packages, or one of Hallow's own PKGBUILDs, pinned to an upstream release by sha256 ([package-sources](docs/decisions/package-sources.md)).
The installer never upgrades the system, so a security fix in a package reaches a machine when you update it with `sudo pacman -Syu`, not through Hallow.
A listed AUR package changes when its maintainer changes it, without Hallow's review; Hallow's own PKGBUILDs change only through a reviewed pull request.
The Gildframe pin, which checks the palette, names a Gildframe release and its binaries' SHA-256, and moves through a pull request a workflow opens for each new release ([gildframe-pin](docs/decisions/gildframe-pin.md)).
Its commit is unsigned, so `main` doesn't require signed commits; the maintainer, who alone merges, checks for unsigned ones in review.
Dependabot keeps the GitHub Actions, npm, and pre-commit dependencies current after a 7-day cooldown, and pnpm refuses package versions younger than that.
