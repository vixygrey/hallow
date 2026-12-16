# AGENTS.md

Guidance for AI coding agents working in this repository.
People should start with the [README](README.md), [CONTRIBUTING.md](CONTRIBUTING.md), and the decision records in [docs/decisions/](docs/decisions/); this file is the short version for agents.

## What this project is

Hallow is a Nix flake that sets up a Ryoku on NixOS machine: the Ryoku desktop, dressed in the Estate theme, with the shell, configuration files, and applications its hosts choose.
It defines three hosts (`gaming`, `dev-desktop`, and `dev-laptop`) from shared modules, with applications grouped into circles that each host turns on or off.

**Current status: working.**
CI's `nix` job evaluates every host on each pull request, and builds Gildframe to check `theme/palette.json`, but nothing builds a host in CI, so a change is only proven on a machine by `nh os switch`.

## Read before you change anything

| If you are changing...                                                         | Read first                                                                                                                                     |
| :----------------------------------------------------------------------------- | :--------------------------------------------------------------------------------------------------------------------------------------------- |
| Anything                                                                       | The index in [docs/decisions/](docs/decisions/)                                                                                                |
| A design choice                                                                | The relevant record in [docs/decisions/](docs/decisions/)                                                                                      |
| Any user-facing text, script output, or wording a model reads                  | [ADR-0002](docs/decisions/0002-plain-meaning-beside-the-theme.md), the [Theme rules](#theme-rules) below, and [CONVENTIONS.md](CONVENTIONS.md) |
| A file Home Manager writes into `~/.config`, or anything Ryoku also configures | [ADR-0006](docs/decisions/0006-ryoku-files-by-ryokus-own-mechanisms.md) and "Who owns what" in the [README](README.md)                         |
| Which packages a host installs                                                 | [ADR-0004](docs/decisions/0004-unfree-packages-by-name.md) and [Hallow's own rules](#hallows-own-rules) below                                  |
| How pull requests land, `land.yml`, or CI's `commits` job                      | [ADR-0007](docs/decisions/0007-land-workflow.md)                                                                                               |
| The firewall, kernel hardening, or journal and coredump limits                 | [ADR-0008](docs/decisions/0008-host-hardening.md)                                                                                              |
| `theme/palette.json`, the Estate colours, or the Gildframe flake input         | [ADR-0009](docs/decisions/0009-palette-from-gildframe.md)                                                                                      |
| The `sandbox` command, the `omp` wrapper, or what sandboxed code can see       | [ADR-0010](docs/decisions/0010-sandbox.md)                                                                                                     |
| `flake.lock`, a flake input, or how updates reach machines                     | [ADR-0012](docs/decisions/0012-committed-flake-lock.md)                                                                                        |

Add a row whenever a decision record governs a specific area of the code.

## Document hierarchy

Documents are layered; derived documents must never contradict their sources.

1. `docs/decisions/NNNN-*.md`: design decisions. **Never edit an accepted decision's substance.** Write a new record that supersedes it, and mark the old one `Superseded by ADR-NNNN`.
2. Everything else: the other documents and the code.

Behavior changes start in the documents. Code follows.
When you change a source document, update every derived document **in the same change**.

## Writing style

- **One sentence per line** in prose, so diffs stay readable.
- State targets as targets and measurements as measurements. Never present an unmeasured figure as a result.
- Put costs and limitations next to the feature they belong to. Be candid about weak spots.
- Plain, direct language. Avoid "magic", "seamless", "simply", "just", and "AI-powered".
- Every themed word has a plain meaning nearby ([ADR-0002](docs/decisions/0002-plain-meaning-beside-the-theme.md)), and the [Theme rules](#theme-rules) below decide where the theme may appear.
- Hallow's voice and its own words (circles, sigils, vestments) are in [CONVENTIONS.md](CONVENTIONS.md).

## Theme rules

Hallow is a room in the estate, the shared theme across [vixygrey](https://github.com/vixygrey)'s repositories; each repository is a room in it.
Where the theme may and may not appear is set once for every room, in the [Theme rules](https://github.com/vixygrey/vixygrey/blob/main/.assets/BRAND.md#theme-rules) of the estate's master guide.
Follow them, and change them in the master guide, never with a copy here.
Hallow adds one stricter rule of its own, in [ADR-0002](docs/decisions/0002-plain-meaning-beside-the-theme.md): machine-facing text (Nix option names, file paths, commands, and `ERROR:` prefixes) never changes for the theme.

## Hallow's own rules

- **Preview before switching.** Document `nh os switch`, which shows what will change first, never a path that switches unseen.
- **Ryoku's files stay Ryoku's** ([ADR-0006](docs/decisions/0006-ryoku-files-by-ryokus-own-mechanisms.md)). Never have Home Manager write a file Ryoku ships or seeds. A file Ryoku lays at every login goes into `~/.config/ryoku/user_edits/` as a regular file, copied in by `home/common.nix`, never as a Home Manager link. A file matugen renders, such as yazi's `theme.toml`, goes there too, and `estate-look` turns that app off in Ryoku's per-app list so the render leaves it alone. A file Ryoku seeds once, such as Fastfetch's or Starship's, goes through Ryoku's own mechanism for it: the Estate rice or a Starship layout. Inside `~/.config/ryoku`, write only in `user_edits/` and `rices/estate/`.
- **Every sigil uses the Estate palette** in `theme/palette.json`, which `./scripts/check-palette` enforces. That file is generated from Gildframe's `palettes/estate.kdl`, the single Estate palette, by `gildframe paint json`; never edit it by hand, and change a colour in `estate.kdl` first ([ADR-0009](docs/decisions/0009-palette-from-gildframe.md)).
- **Prefer nixpkgs.** An app nixpkgs lacks gets a small derivation in `pkgs/`, pinned to an upstream release by sha256 and reviewable on its own.
- **Unfree packages only by name**, through `hallow.unfree` ([ADR-0004](docs/decisions/0004-unfree-packages-by-name.md)).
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

Use [Jujutsu](https://jj-vcs.github.io/jj/) (`jj`) by default, and fall back to `git` only for what jj can't do.
A clone is colocated (`jj git init --colocate` once, in an existing git clone): `.jj/` and `.git/` sit side by side, so GitHub and every git tool see an ordinary git repository, and jj picks up anything done with `git` on its next command.
The rules below hold whichever tool makes the commit.

### Commands

| Step                                 | jj (default)                                            | git (fallback)                                                            |
| :----------------------------------- | :------------------------------------------------------ | :------------------------------------------------------------------------ |
| Start work from the latest `main`    | `jj git fetch`, then `jj new main@origin`               | `git fetch`, then `git switch -c <branch> origin/main`                    |
| Write the commit message             | `jj describe -m "<message>"`                            | `git commit -m "<message>"`                                               |
| Start the next commit                | `jj new`                                                | Stage and commit again                                                    |
| Name the branch                      | `jj bookmark create <branch> -r <commit>`               | Named when created, above                                                 |
| Stay current with `main`             | `jj git fetch`, then `jj rebase -o main@origin`         | `git fetch`, then `git rebase origin/main`                                |
| Fold a fix into an earlier commit    | `jj absorb`, or `jj squash --into <commit>`             | `git commit --fixup <commit>`, then `git rebase --autosquash origin/main` |
| Check every commit before pushing    | No jj equivalent: use git                               | `git rebase --exec ./scripts/verify origin/main`                          |
| Push the branch                      | `jj push --bookmark <branch>`                           | `git push -u origin <branch>`                                             |
| Find the commit that broke something | `jj bisect run --range <good>..<bad> -- <test command>` | `git bisect run <test command>`                                           |

Hallow's own jj configuration, `dotfiles/.config/jj/conf.d/estate.toml`, signs your commits as `jj git push` sends them, stores text with LF line endings, and provides `jj push`.
jj doesn't read git's configuration, so give it your identity and signing key once in your own (`jj config edit --user`):

```toml
[user]
name = "Your Name"
email = "you@example.com" # the email GitHub verifies your signatures against

[signing]
backend = "ssh" # or "gpg"
key = "/path/to/your-signing-key.pub"
```

Commits made with git are signed by git's own settings, as before.
To check signatures locally, set `signing.backends.ssh.allowed-signers` to the same allowed-signers file as git's `gpg.ssh.allowedSignersFile`.
Push with `jj push`, never plain `jj git push`.
`jj push` scans the commits being pushed for secrets with gitleaks, runs this repository's pre-push hooks from `.pre-commit-config.yaml`, and then runs `jj git push` with the same arguments.
With git, install the hooks once, so they scan staged changes before each commit and the commits being pushed before each push: `pre-commit install --hook-type pre-commit --hook-type pre-push`.

### Trunk-based development

- `main` is the trunk. It is always releasable: every host evaluates, every check passes, and the docs are consistent.
- All work happens on short-lived branches (bookmarks, in jj) cut from the latest `main`, landed within a day or two.
- Name branches `<type>/<issue-number>-<short-slug>`, for example `feat/12-config-loader` or `docs/15-install-guide`.
- Rebase on `main` to stay current; never merge `main` into a branch.
- Every change lands through a pull request, without squashing, so each atomic commit reaches `main` intact ([ADR-0007](docs/decisions/0007-land-workflow.md)).
  The `Land` workflow lands it, never GitHub's merge button, as [Pull requests](#pull-requests) describes.
- Every commit is signed with a key on its author's GitHub account, whichever tool makes it.
- Unfinished capabilities stay unwired from user-facing surfaces (not enabled on any host or offered as an option) until they are done.

### Issue before code

Every change, including documentation, starts with a GitHub issue.

1. **Open or find the issue first.** File it with the form that fits: Grievance (bug report), Petition (feature request), or Writ (planned work). It states the problem, why it matters, the acceptance criteria, and the decision records it touches.
2. **Agree on the approach** in the issue when the change involves a design choice, before writing code.
3. **Branch from `main`** using the issue number in the branch name.
4. **Link everything back:** commits reference the issue in a `Refs: #N` footer, and the pull request closes it with `Closes #N`.

If you cannot create or find an issue, stop and ask a human to create one. Do not start the work without it.
The one exception is Dependabot's update pull requests, which describe themselves.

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

Earlier commits put the issue number in the summary, such as `(#148)`; new commits use the `Refs:` footer instead.

### Pull requests

- **Title:** a Conventional Commit summary.
- **Body:** `Closes #N`; what changed and why; the decision records affected; how it was verified (checks, `nh os switch` on a host, manual checks); any follow-up issues opened. The pull request template has a heading for each.
- **Size:** small enough to review in one sitting.
- **Land** with the `Land` workflow, which pushes the pull request's head commit to `main` as a fast-forward, so the commits keep their hashes and their authors' signatures:
  1. Rebase the branch on the current `main`, and wait for every required check to pass on its head commit.
  2. Start `Land` from `main`, in the Actions tab or with `gh workflow run land.yml --ref main -f pull-request=<number>`.
  3. Its `check` job runs `quickening land-check <number>`, which refuses the pull request, saying what to do next, unless every rule on `main` holds for it.
  4. The maintainer approves the `push` job, which pushes the checked commit with the `land` environment's deploy key.
     GitHub marks the pull request merged and closes its issue.
- **Why a workflow.** GitHub's "Rebase and merge" rewrites each commit and can't sign the result, and "Squash and merge" signs with GitHub's key and lands one commit in place of the atomic ones.
  A fast-forward push needs a bypass, and only the deploy key holds one, because a bypass held by an account goes with every credential that acts as it.
- **The cost.** `land-check` stands in for every rule the deploy key bypasses, so it refuses any rule or setting it can't verify, and a new rule on `main` blocks landing until `land-check` verifies it.
  Anyone who can approve the `push` job, or add a deploy key, can still put a commit on `main`; both stay with the maintainer.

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
```

`./scripts/verify` runs shfmt, ShellCheck, Prettier, and the palette check, then `./scripts/check-flake`, which evaluates every host and checks that `theme/palette.json` is still Gildframe's output for `estate.kdl`.
The flake evaluation needs Nix on x86_64 Linux; elsewhere `verify` says it skipped it (set `HALLOW_REQUIRE_NIX=1` to make that an error), and CI's `nix` job runs it.
Run `./scripts/verify` before every pull request; CI runs the same script on every pull request and every push to `main`.

## When you're unsure

- If a request conflicts with an accepted decision, stop and say so instead of quietly diverging.
- If a feature might fall outside the project's scope, ask before building it.
- Prefer a smaller, complete change over a larger, partial one, but never a smaller incorrect one.
