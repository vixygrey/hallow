# Conventions

## Git

Hallow uses an issue-first, trunk-based workflow with atomic commits and rebase-merge only.

- **Start from an issue.** Open or pick a GitHub issue before writing code, with the form that
  fits: Grievance (bug report), Petition (feature request), or Writ (planned work). One pull request
  closes one issue, with `Closes #N` in its description, and the pull request template has a
  heading for each part of the description.
- **Branch briefly.** Branch from the current `main`, keep the branch short-lived, and bring it up
  to date with `git rebase origin/main`. Never merge `main` into a branch.
- **Commit atomically.** Each commit is one logical change: it builds, passes `./scripts/verify`,
  and makes sense on its own. Keep refactors, behavior changes, catalog changes, and docs in
  separate commits when they can stand alone. Tests travel with the change they cover.
- **Write clear messages.** Use a Conventional Commits type (`feat`, `fix`, `refactor`, `docs`,
  `test`, `ci`, `build`, `chore`), an imperative summary under 72 characters, and the issue number:
  `feat: add the hallow launcher (#148)`. Explain why in the body when it isn't obvious.
- **Clean up before merging.** Rebase-merge puts every commit on `main` exactly as it is, so tidy
  the branch first: squash fixups into the commit they fix (`git commit --fixup` and
  `git rebase --autosquash`), and drop "wip" or "address review" commits.
- **CI checks every commit.** For a pull request with more than one commit, the `commits` job runs
  `./scripts/verify` on each commit, oldest first. Run the same check locally before you push:
  `git rebase --exec ./scripts/verify origin/main`.
- **Rebase-merge only.** Merge pull requests with GitHub's "Rebase and merge" once CI passes. No
  squash merges and no merge commits, so `main` stays linear and every commit on it is one the
  author wrote and verified.

## Voice

Hallow speaks like a careful witch who is also a careful sysadmin: calm, ceremonial, a little
ominous, and never vague. The theme is a warded threshold. Hallow consecrates a machine and lets
nothing in uninvited. Tagline: _Nothing enters uninvited._

- **Clarity outranks atmosphere.** Every themed phrase sits next to its plain meaning, or the
  plain meaning is obvious from context. Safety warnings, secrets notices, and destructive steps
  are stated plainly first.
- **Calm, not cute.** No puns, no exclamation marks, no spooky filler. One ritual phrase per
  sentence is plenty.
- **Docs speak to "you"** and call the tool **Hallow** (not "the setup" or "the installer").
- **Keep machine-facing text plain.** Nix option names, file paths, commands and `ERROR:`
  prefixes in the scripts never change for the theme.
- 🕯️ is Hallow's signature (consecration and vigil). It appears where Hallow signs its name: the
  repo description and the README title. Nowhere else.

## Vocabulary

Hallow keeps a few words of its own. Each has a plain meaning, and the plain one is always
fine to use.

| Term         | Meaning                                                     |
| ------------ | ----------------------------------------------------------- |
| circle       | a group of applications, toggled per host                   |
| sigils       | the configuration files Hallow draws                        |
| vestments    | the Estate palette and theme                                |
| scry         | preview what will change (`nh os switch` shows it first)    |
| old ward     | an existing file of yours that Home Manager moves aside     |
| consecration | installing NixOS and switching to this flake the first time |
