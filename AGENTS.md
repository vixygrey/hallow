# AGENTS.md

Guidance for AI coding agents working in this repository.
People should start with the [README](README.md), [CONTRIBUTING.md](CONTRIBUTING.md), and the decision records in [docs/decisions/](docs/decisions/); this file is the short version for agents.

## What this project is

Hallow is a Nix flake that sets up a NixOS machine: the Noctalia desktop shell on Hyprland, dressed in the Estate theme, with the shell, configuration files, and applications its hosts choose.
It defines three hosts (`gaming`, `dev-desktop`, and `dev-laptop`) from shared modules, with applications grouped into circles that each host turns on or off.

**Current status: working.**
CI's `nix` job evaluates every host on each pull request, and its `palette` job builds Gildframe to check `theme/palette.json`, but nothing builds a host in CI, so a change is only proven on a machine by `nh os switch`.

## Read before you change anything

| If you are changing...                                                                      | Read first                                                                                                                                    |
| :------------------------------------------------------------------------------------------ | :-------------------------------------------------------------------------------------------------------------------------------------------- |
| Anything                                                                                    | The index in [docs/decisions/](docs/decisions/)                                                                                               |
| A design choice                                                                             | The relevant record in [docs/decisions/](docs/decisions/)                                                                                     |
| Any user-facing text, script output, or wording a model reads                               | [themed-vocabulary](docs/decisions/themed-vocabulary.md), the [Theme rules](#theme-rules) below, and [CONVENTIONS.md](CONVENTIONS.md)         |
| A file placed in your home, or the desktop (Ryoku, Hyprland, Noctalia, the greeter, GTK)    | [desktop](docs/decisions/desktop.md) and "Who owns what" in the [README](README.md)                                                           |
| Which packages a host installs                                                              | [unfree-packages](docs/decisions/unfree-packages.md) and [Hallow's own rules](#hallows-own-rules) below                                       |
| The CachyOS installer's package lists in `packages/`, or `pkgbuilds/`                       | [package-sources](docs/decisions/package-sources.md)                                                                                          |
| How pull requests land, or CI's `commits` job                                               | Muniment's [landing](https://github.com/vixygrey/muniment/blob/main/docs/decisions/landing.md) and [flake-lock](docs/decisions/flake-lock.md) |
| The version control tool, or the hooks that scan for secrets                                | Muniment's [version-control](https://github.com/vixygrey/muniment/blob/main/docs/decisions/version-control.md)                                |
| The firewall, kernel hardening, journal and coredump limits, or the files in `system/base/` | [host-hardening](docs/decisions/host-hardening.md)                                                                                            |
| `theme/palette.json`, the Estate colours, or the Gildframe pin (`theme/gildframe.rev`)      | [palette](docs/decisions/palette.md)                                                                                                          |
| The `sandbox` command, the `omp` wrapper, or what sandboxed code can see                    | [sandbox](docs/decisions/sandbox.md) and [design.md](docs/design.md#sandbox)                                                                  |
| `flake.lock`, a flake input, or how updates reach machines                                  | [flake-lock](docs/decisions/flake-lock.md)                                                                                                    |

Add a row whenever a decision record governs a specific area of the code.

## Document hierarchy

Documents are layered; derived documents must never contradict their sources.

1. `docs/decisions/<topic>.md`, and the estate-wide records in Muniment: design decisions, recorded only above the threshold in Muniment's [decision-records](https://github.com/vixygrey/muniment/blob/main/docs/decisions/decision-records.md).
   **A changed decision is rewritten in place**, after the maintainer approves its decision paragraph in the issue, with a dated History line that links the last commit holding the old text.
2. Everything else: the other documents and the code.

Behavior changes start in the documents. Code follows.
When you change a source document, update every derived document **in the same change**.

## Writing style

- **One sentence per line** in prose, so diffs stay readable.
- State targets as targets and measurements as measurements. Never present an unmeasured figure as a result.
- Put costs and limitations next to the feature they belong to. Be candid about weak spots.
- Plain, direct language. Avoid "magic", "seamless", "simply", "just", and "AI-powered".
- Every themed word has a plain meaning nearby ([themed-vocabulary](docs/decisions/themed-vocabulary.md)), and the [Theme rules](#theme-rules) below decide where the theme may appear.
- Hallow's voice and its own words (circles, sigils, vestments) are in [CONVENTIONS.md](CONVENTIONS.md).

## Theme rules

Hallow is a room in the estate, the shared theme across [vixygrey](https://github.com/vixygrey)'s repositories; each repository is a room in it.
Where the theme may and may not appear is set once for every room, in the [Theme rules](https://github.com/vixygrey/muniment/blob/main/.assets/BRAND.md#theme-rules) of the estate's master guide.
Follow them, and change them in the master guide, never with a copy here.
Hallow adds one stricter rule of its own, in [themed-vocabulary](docs/decisions/themed-vocabulary.md): machine-facing text (Nix option names, file paths, commands, and `ERROR:` prefixes) never changes for the theme.

## Hallow's own rules

- **Preview before switching.** Document `nh os switch`, which shows what will change first, never a path that switches unseen.
- **Each desktop file goes in Ryoku's way for its kind** ([desktop](docs/decisions/desktop.md)). On CachyOS, Ryoku owns the desktop and `~/.config/ryoku`: check a file's kind with `ryoku owner` before placing it, and never write `hypr/user.lua` or `zsh/user.zsh`. On the NixOS hosts, until the cut-over, Home Manager writes every desktop file, and Noctalia's app templates stay off.
- **Every sigil uses the Estate palette** in `theme/palette.json`, which `./scripts/check-palette` enforces. That file is generated from Gildframe's `palettes/estate.kdl`, the single Estate palette, by `gildframe paint json`; never edit it by hand, and change a colour in `estate.kdl` first ([palette](docs/decisions/palette.md)).
- **Prefer nixpkgs.** An app nixpkgs lacks gets a small derivation in `pkgs/`, pinned to an upstream release by sha256 and reviewable on its own.
- **Unfree packages only by name**, through `hallow.unfree` ([unfree-packages](docs/decisions/unfree-packages.md)).
- **Keep every host evaluating.** `./scripts/check-flake` (CI's `nix` job) must pass.

## Do it right the first time

Quality is not traded for speed or effort in this repository.
The correct solution is the only acceptable solution, however much work it takes.

- **No hacks, workarounds, or shortcuts.** Fix the root cause, not the symptom.
- **No deferred correctness.** Do not leave `TODO`, `FIXME`, or "temporary" code that papers over a known problem. If something is out of scope, it gets its own issue, and the current change stays correct without it.
- **Never silence a signal.** Do not disable, skip, or weaken checks, lints, CI jobs, or warnings to get a change through. A suppressed lint needs a comment explaining why the lint is wrong in that exact place.
- **Never swallow errors.** No ignored results, empty catch-alls, or fallbacks that hide a failure.
- **No special cases to pass a check.** Checks verify behavior; code never detects or bends around them.
- **Fix the design when the design is wrong.** If the right solution conflicts with a decision record, stop, write a new record first, then implement.
- **If the right fix is bigger than the task, say so.** Stop, explain what the correct solution requires, and get agreement to widen the scope. Do not ship a smaller workaround in its place.
- Effort, time, and the size of a diff are never reasons to choose a lesser solution. When in doubt, ask rather than compromise.

## Version control

Use `git`, and no other version control tool (Muniment's [version-control](https://github.com/vixygrey/muniment/blob/main/docs/decisions/version-control.md)).

### Commands

| Step                                 | Command                                                                   |
| :----------------------------------- | :------------------------------------------------------------------------ |
| Start work from the latest `main`    | `git fetch`, then `git switch -c <branch> --no-track origin/main`         |
| Commit                               | Stage the change, then `git commit`                                       |
| Stay current with `main`             | `git fetch`, then `git rebase origin/main`                                |
| Fold a fix into an earlier commit    | `git commit --fixup <commit>`, then `git rebase --autosquash origin/main` |
| Check every commit before pushing    | `git rebase --exec ./scripts/verify origin/main`                          |
| Push the branch                      | `git push -u origin <branch>`                                             |
| Push it again after a rebase         | `git push --force-with-lease`                                             |
| Find the commit that broke something | `git bisect start <bad> <good>`, then `git bisect run <test command>`     |

Every commit you make must be signed, so set up signing once on each machine (`git config --global --edit`):

```gitconfig
[user]
    name = Your Name
    email = you@example.com  # the email GitHub verifies your signatures against
    signingkey = /path/to/your-signing-key.pub

[gpg]
    format = ssh  # or "openpgp"

[commit]
    gpgsign = true

[tag]
    gpgsign = true
```

Install the hooks once in each clone, before the first commit: `pre-commit install --hook-type pre-commit --hook-type pre-push`.
They scan staged changes before each commit, and the commits being pushed before each push, for secrets with gitleaks.
Cloning doesn't install them, and without them nothing scans on your machine.
Never skip them with `--no-verify`.

### Trunk-based development

- `main` is the trunk. It is always releasable: every host evaluates, every check passes, and the docs are consistent.
- All work happens on short-lived branches cut from the latest `main`, landed within a day or two.
- Name branches `<type>/<issue-number>-<short-slug>`, for example `feat/12-config-loader` or `docs/15-install-guide`.
- Rebase on `main` to stay current; never merge `main` into a branch.
- Every change lands through a pull request, without squashing, so each atomic commit reaches `main` intact (Muniment's [landing](https://github.com/vixygrey/muniment/blob/main/docs/decisions/landing.md)).
  It lands as a merge commit of a branch that is up to date with `main`, as [Pull requests](#pull-requests) describes.
- Every commit a person makes is signed with a key on their GitHub account.
  The one exception is the lock update workflow's commit, which can't be signed, so `main`'s ruleset doesn't require signatures and review checks them instead ([flake-lock](docs/decisions/flake-lock.md)).
- Unfinished capabilities stay unwired from user-facing surfaces (not enabled on any host or offered as an option) until they are done.

### Issue before code

Every change, including documentation, starts with a GitHub issue.

1. **Open or find the issue first.** File it with the form that fits: Grievance (bug report), Petition (feature request), or Writ (planned work). It states the problem, why it matters, the acceptance criteria, and the decision records it touches.
2. **Agree on the approach** in the issue when the change involves a design choice, before writing code.
3. **Branch from `main`** using the issue number in the branch name.
4. **Link everything back:** commits reference the issue in a `Refs: #N` footer, and the pull request closes it with `Closes #N`.

If you cannot create or find an issue, stop and ask a human to create one. Do not start the work without it.
The exceptions are Dependabot's update pull requests and the lock update workflow's (`build/flake-lock`), which describe themselves.

### Atomic commits

- One logical change per commit. Every commit passes `./scripts/verify` on its own, so bisecting always works; CI's `commits` job checks each commit of a pull request, oldest first.
- Documents and the code that implements them go in the same commit when they change together.
- Separate refactors from behavior changes: the refactor commit first, then the change.
- Fold fixes into the commit they belong to before opening a pull request, so no `wip` or `address review` commits reach `main`.
- Never commit secrets, credentials, or generated build output.

### Conventional Commits

Follow [Conventional Commits 1.0.0](https://www.conventionalcommits.org/en/v1.0.0/):

```text
<type>(<optional scope>): <imperative summary, lowercase, no period>

<body: what changed and why, wrapped at 72 columns>

Refs: #<issue>
```

- **Types:** `feat`, `fix`, `docs`, `test`, `refactor`, `perf`, `build`, `ci`, `chore`, `revert`, and `sec` for a change made for security, such as a fix for a vulnerability or a hardening.
- **Scopes:** a module, circle, or host, or a document area such as `adr` or `docs`.
- **Breaking changes:** add `!` after the type or scope, and a `BREAKING CHANGE:` footer describing the migration.
- **Merge commits** keep GitHub's default message, "Merge pull request #N from <branch>", and are the one exception: changelog tools skip them, so each change is counted once, from its own commits.

Earlier commits put the issue number in the summary, such as `(#148)`; new commits use the `Refs:` footer instead.

### Pull requests

- **Title:** a Conventional Commit summary.
- **Body:** `Closes #N`; what changed and why; the decision records affected; how it was verified (checks, `nh os switch` on a host, manual checks); any follow-up issues opened. The pull request template has a heading for each.
- **Size:** small enough to review in one sitting.
- **Land** with GitHub's **Create a merge commit** button, the only merge method the repository allows:
  1. Rebase the branch on the current `main`, so the merge commit holds the same files CI tested.
     Never use the **Update branch** button to merge `main` into the branch.
  2. Wait for every required check to pass on the head commit.
  3. The maintainer merges it, with GitHub's default message.
     The branch's commits land unchanged, with their hashes and their authors' signatures, and GitHub signs the merge commit.
- **Why merge commits.** GitHub's "Rebase and merge" rewrites each commit and can't sign the result, and "Squash and merge" signs with GitHub's key and lands one commit in place of the atomic ones.
  A merge commit keeps both, with no bypass of the rules on `main`, so GitHub enforces every one of them.
- **The cost.** History on `main` isn't linear.
  Use `git log --first-parent` to see one line for each pull request, and `git bisect --first-parent` to find the pull request that broke something before the commit.
  The rules on `main` can't refuse merge commits, so CI's `commits` job refuses a pull request that contains one.

### GitHub CLI

These `gh` commands run without asking first:

- every `gh issue` command except `gh issue delete` and `gh issue transfer`;
- `gh pr create`, `gh pr checkout`, `gh pr status`, `gh pr checks`, `gh pr view`, and `gh pr list`;
- `gh run list`, `gh run watch`, and `gh run view`.

Every other `gh` command needs the user's approval, each time, before it runs: for example `gh pr merge`, `gh pr edit`, `gh pr comment`, `gh issue delete`, `gh repo`, `gh release`, and `gh api`.
Say what the command will do and wait for a yes; approval for one command never covers the next.

## Checks

```sh
mise trust && mise install   # once: Node, pnpm, and shfmt at the versions mise.toml pins
pnpm install --frozen-lockfile
./scripts/verify
./scripts/check-flake   # requires Nix on x86_64 Linux; evaluates every host, checks palette.json
./scripts/check-gildframe   # requires git, jq and rustup; builds Gildframe, checks palette.json
hedgewitch tend   # decision records and requirement areas, with the Hedgewitch release CI pins
```

`./scripts/verify` runs shfmt, ShellCheck, Prettier, `./scripts/check-install` (which runs the CachyOS installer #347 is building against stand-in commands), and the palette check, then `./scripts/check-flake`, which evaluates every host and checks that `theme/palette.json` is still Gildframe's output for `estate.kdl`.
`hedgewitch tend` checks the decision records and requirement areas against Muniment's formats (Muniment's [ci](https://github.com/vixygrey/muniment/blob/main/docs/decisions/ci.md)); CI's `Checks` job runs it after `./scripts/verify`.
CI's `palette` job runs `./scripts/check-gildframe`, the same palette check without Nix, at the Gildframe commit `theme/gildframe.rev` pins.
The flake evaluation needs Nix on x86_64 Linux; elsewhere `verify` says it skipped it (set `HALLOW_REQUIRE_NIX=1` to make that an error), and CI's `nix` job runs it.
CI's system job runs `./scripts/check-system`, which needs nft and systemd, on the files the installer places in `/etc`.
A change to the sandbox must also pass `./scripts/check-sandbox` on a dev machine before it lands ([sandbox](docs/decisions/sandbox.md)); CI can't run it.
Run `./scripts/verify` before every pull request; CI runs the same script on every pull request and every push to `main`.

## When you're unsure

- If a request conflicts with an accepted decision, stop and say so instead of quietly diverging.
- If a feature might fall outside the project's scope, ask before building it.
- Prefer a smaller, complete change over a larger, partial one, but never a smaller incorrect one.
