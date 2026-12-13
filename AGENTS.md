# Hallow

- Run `./scripts/verify` before declaring repository work complete.
- Keep both hosts evaluating: `./scripts/check-flake` (CI's `nix` job) must pass.
- Preview before switching: document `nh os switch`, never a path that switches unseen.
- Never have Home Manager write a file Ryoku materializes into `~/.config`; lay it over through
  `~/.config/ryoku/user_edits/` instead. Never write inside `~/.config/ryoku` otherwise.
- Hold every sigil to the Estate palette in `theme/palette.json` (`./scripts/check-palette`).
- Prefer nixpkgs. An app nixpkgs lacks gets a small derivation in `pkgs/`, pinned to an upstream
  release by sha256 and reviewable on its own.
- Allow unfree packages only by name, through `hallow.unfree`.
- Follow the voice in [CONVENTIONS.md](CONVENTIONS.md) for user-facing text, and the estate's
  [Theme rules](https://github.com/vixygrey/vixygrey/blob/main/.assets/BRAND.md#theme-rules)
  for where the theme may appear.
- Use an Issue First git workflow: every change starts from a GitHub issue.
- Use a trunk-based git workflow: short-lived branches from `main`, kept current by rebasing onto
  `main`, never by merging `main` in.
- Make atomic commits: each commit is one logical change that passes `./scripts/verify` on its own.
- Merge pull requests with rebase-merge only. No squash merges and no merge commits.
- Follow the Git section of [CONVENTIONS.md](CONVENTIONS.md) for commit messages and branch cleanup.
