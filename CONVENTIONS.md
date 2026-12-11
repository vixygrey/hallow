# Conventions

## Code

- Use Python standard-library APIs in runtime modules.
- Keep package installation, archive handling, and home-file deployment in their existing modules.
- Test observable safety behavior with `unittest` and temporary directories.
- Treat catalog changes as behavior changes and run `./scripts/verify`.
- Do not run the installer with `sudo` or add automatic host mutation.
- Do not weaken symlink, traversal, checksum, conflict-preservation, or explicit-trust checks.

## Git

Hallow uses an issue-first, trunk-based workflow with atomic commits and rebase-merge only.

- **Start from an issue.** Open or pick a GitHub issue before writing code. One pull request closes
  one issue, with `Closes #N` in its description.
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
- **Keep machine-facing text plain.** Status tokens (`INSTALLED`, `PLANNED`, `BLOCKED`,
  `UNCHANGED`, `PRESERVE`, …), JSON keys, exit codes, and `ERROR:` prefixes never change for the
  theme. Scripts and tests depend on them.
- 🕯️ is Hallow's signature (consecration and vigil). It appears where Hallow signs its name: the
  repo description, the README title, and the sealed-rite message. Nowhere else.

## Vocabulary

| Term         | Meaning                                      | Themed flag   | Plain flag     |
| ------------ | -------------------------------------------- | ------------- | -------------- |
| the rite     | one run of `./setup.sh`                      |               |                |
| circle       | profile; `terminal` is the inner circle      | `--circle`    | `--profile`    |
| grimoire     | the catalog                                  | `--grimoire`  | `--list`       |
| summon       | select catalog entries                       | `--summon`    | `--only`       |
| banish       | exclude entries                              | `--banish`    | `--skip`       |
| stranger     | third-party source                           |               |                |
| invite       | approve a third-party source for one run     | `--invite`    | `--trust`      |
| sigils       | managed configuration files                  |               |                |
| vestments    | desktop palette and wallpaper                |               |                |
| scry         | read-only preview, or a read-only file diff  | `--scry`      | `--diff`       |
| bind         | apply; the only way anything changes         | `--bind`      | `--apply`      |
| inscribe     | write a plan file                            | `--inscribe`  | `--plan-out`   |
| bind a plan  | apply a plan file                            | `--bind-plan` | `--apply-plan` |
| divine       | read-only machine readiness                  | `--divine`    | `--doctor`     |
| keep vigil   | read-only installation status                | `--vigil`     | `--status`     |
| old ward     | an existing file Hallow preserves            |               |                |
| break a ward | approve replacing one exact conflicting file |               | `--replace`    |
| sealed       | an apply finished                            |               |                |
| consecration | the machine commissioning runbook            |               |                |

Themed flags are exact argparse synonyms of the plain flags, never separate code paths. Add a
themed alias only alongside its plain flag, add it to the completion scripts, and cover it in
`tests/test_interactive.py`.
