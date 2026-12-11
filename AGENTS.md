# Hallow

- Run `./scripts/verify` before declaring repository work complete.
- Preserve preview-first behavior and never add implicit `--apply` (`--bind`) paths.
- Keep Python runtime code limited to Python 3.11+ standard-library dependencies.
- Keep Rust dependencies to few, well-known crates: pinned in `Cargo.lock`, built with `--locked`,
  and passing `cargo deny check` ([deny.toml](deny.toml)). Add a crate only with a reason in the
  commit message, and extend the license allow list in the same commit.
- Preserve home-file conflict, symlink, checksum, and source-approval safeguards.
- Keep catalog entries explicit, pinned where the route supports pinning, and reviewable.
- Follow the voice and vocabulary in [CONVENTIONS.md](CONVENTIONS.md) for user-facing text.
- Use an Issue First git workflow: every change starts from a GitHub issue.
- Use a trunk-based git workflow: short-lived branches from `main`, kept current by rebasing onto
  `main`, never by merging `main` in.
- Make atomic commits: each commit is one logical change that passes `./scripts/verify` on its own.
- Merge pull requests with rebase-merge only. No squash merges and no merge commits.
- Follow the Git section of [CONVENTIONS.md](CONVENTIONS.md) for commit messages and branch cleanup.
