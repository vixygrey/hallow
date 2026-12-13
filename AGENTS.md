# Hallow

- Run `./scripts/verify` before declaring repository work complete.
- Follow the voice in [CONVENTIONS.md](CONVENTIONS.md) for user-facing text.
- Use an Issue First git workflow: every change starts from a GitHub issue.
- Use a trunk-based git workflow: short-lived branches from `main`, kept current by rebasing onto
  `main`, never by merging `main` in.
- Make atomic commits: each commit is one logical change that passes `./scripts/verify` on its own.
- Merge pull requests with rebase-merge only. No squash merges and no merge commits.
- Follow the Git section of [CONVENTIONS.md](CONVENTIONS.md) for commit messages and branch cleanup.
