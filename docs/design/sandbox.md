---
status: built
decisions: [host-hardening, sandbox]
specs: []
---

# Sandbox

The [sandbox](../decisions/sandbox.md) decision.
Git is the only version control tool on the hosts, so the sandbox shows and protects git's files alone.

## What it shows

- **A `sandbox` command**, from the `developer` circle, runs a command in bubblewrap: `sandbox COMMAND [ARGS...]`, for example `sandbox pnpm install` or `sandbox cargo build`.
- **It sees only what it needs** (an allowlist):
  - the project, read-write: the git repository holding the current directory, or the current directory outside one; your home itself is refused;
  - a home of its own for the project, read-write and kept between runs, for caches and the tools' state ([below](#a-home-per-project));
  - read-only, from your home: git's, mise's, pnpm's and uv's settings, and the tools mise, rustup, pnpm and uv installed (`~/.config/{git,mise,pnpm,uv}`, `~/.gitconfig`, `~/.local/share/mise`, `~/.rustup`, `~/.local/bin`, `~/.local/share/pnpm`);
  - read-only, from the system: `/etc`, `/bin`, `/usr`, `/sys`, the name-service and DNS sockets, and `/sbin`, `/lib` and `/lib64`, which link into `/usr`; CachyOS's `/opt`, where some AUR apps live, stays hidden.
  - Nothing else: no `~/.ssh`, `~/.aws`, browser profiles, `~/.config/gh`, `~/.npmrc` or `~/.cargo/credentials.toml`, and no `$XDG_RUNTIME_DIR`, so no D-Bus, keyring, SSH agent or herdr socket.
- **Plain `omp` is sandboxed**: the `other` circle's `omp` runs OMP in the sandbox, with its settings and state as [below](#omps-settings-and-state). `omp-unsandboxed` runs it without the sandbox, for what needs your keys: signing, pushing, cloud commands.
- **On CachyOS**, `./install` places `pkgs/sandbox.sh` as `/usr/local/bin/sandbox` (developer circle), and the `omp` and `omp-unsandboxed` wrappers beside it (other circle), root-owned, so nothing running as you can swap them.
  OMP itself is the AUR's `oh-my-pi-bin`, at `/usr/bin/omp`, which `/usr/local/bin` comes before on PATH; an OMP downloaded into `~/.local/bin` would come ahead of both, so don't install one there.
  `./install` writes `~/.omp/agent/config.yml` only where there's none, and places `models.yml`, `APPEND_SYSTEM.md` and the Estate theme like Hallow's other files.
- **The network is shared**: OMP needs its models (llama-server on `127.0.0.1:8080`, and the cloud fallbacks) and installs need registries. Sandboxed code holds no credentials of yours to send; Hallow doesn't filter outbound traffic ([host-hardening](../decisions/host-hardening.md)).
- **The environment passes through**, so API keys you export (such as OMP's, from the keyring) reach the command; `SSH_AUTH_SOCK`, `DBUS_SESSION_BUS_ADDRESS`, `XDG_RUNTIME_DIR` and `HERDR_SOCKET_PATH` are removed, since what they point at isn't there.
- **`dev.tty.legacy_tiocsti = 0`** on every host, so no process can push keystrokes into a terminal, and the sandbox can keep OMP's terminal.
- **`sandbox --check`** runs the sandbox and reports, for `~/.ssh`, `~/.aws`, the browser profiles (`~/.zen` and `~/.config/zen`, `~/.mozilla` and `~/.config/mozilla`, and `~/.config/chromium`), `~/.config/gh`, `~/.npmrc`, `~/.cargo/credentials.toml`, the D-Bus and SSH agent sockets, the herdr socket and `$XDG_RUNTIME_DIR/briarcrypt`, whether each exists outside and is hidden inside. It exits 1 if any is visible.

## What it guards against

Git runs commands named in its own files, outside the sandbox, the next time you or your prompt run git there, and a diff doesn't show those files.
Tests on 2026-12-16 with throwaway repositories, on macOS with git 2.56.1, found that making `.git/config` and `.git/hooks` read-only is needed but not enough:

- **`.git/commondir` goes around it.** With `.git/config` and `.git/hooks` untouched, adding a `.git/commondir` file that names another folder made `git status` read that folder's configuration and run its `core.fsmonitor` command.
- **A new repository goes around it.** `git init` in a subfolder, with its own `core.fsmonitor`, ran that command when `git status` ran in the subfolder.
- **Most git work doesn't need those files.** With them unwritable (through macOS's `sandbox-exec`, not bubblewrap), these worked: git add, commit, rebase, fetch, `switch -c` and `worktree add`. `git switch -c NAME origin/main` made the branch but exited 1, because it couldn't record tracking; `--no-track` works. `git branch -m` fails partway. `git branch -d` deletes, with an error printed.

On Linux a mount point can't be renamed, but a folder that contains one can, so `.git` could be moved aside and replaced unless it is a mount point too.
`./scripts/check-sandbox` shows, on a machine, that each of these is stopped or reported under bubblewrap.

## Repository metadata

For every repository in the folder shown:

- The repository folder, each folder between it and the folder shown, and `.git` are mount points, so none can be moved aside and replaced.
- `.git/config`, `.git/config.worktree`, `.git/hooks`, and the same files of submodules under `.git/modules` are read-only.
- The rest of `.git` stays writable, so commits, branches and rebases work.

## A report for what mounts can't stop

`sandbox` records these files before the command starts and compares them when it ends: each repository's metadata above, `commondir`, and any `.git` that is new, changed in kind, or gone.
It names every difference, with what to check, and exits 1.
The record is kept outside the sandbox, in `~/.local/state/hallow/sandbox`, so a run that was killed is compared when `sandbox` next starts there.
It reports; it never deletes or repairs.

## The folder shown

The folder shown is the git repository holding the current directory, or the current directory outside one.
Starting in a folder of repositories, such as `~/Projects`, shows all of them.

## A home per project

Each project's sandbox home is `~/.local/share/sandbox/homes/<folder name>-<hash of its path>`.
A folder of repositories is one project, with one home.
ClamAV's weekly scan covers `homes`.

## OMP's settings and state

- One copy of each global file, in `~/.omp/agent`, is shown read-only to every project: `config.yml`, `models.yml`, `APPEND_SYSTEM.md`, `AGENTS.md`, and the `themes`, `skills` and `extensions` folders, where they exist.
  Nothing is copied per project, so nothing has to be kept in sync.
  You change them outside the sandbox: in Hallow for the files it manages, otherwise by editing them or with `omp-unsandboxed`.
- Everything else OMP writes, including sign-ins, prompt history and transcripts, goes in the project's own sandbox home.
  Sandboxed OMP sees nothing else in `~/.omp`.
- A project's own `AGENTS.md` is part of the project, so it stays writable and its changes show in a diff.
- How `config.yml` is shared depends on a test with the OMP version Hallow pins: shown read-only in place, or, if OMP can't run that way, passed with its `--config` option, which loads an extra settings file for one run.

## Sockets

`sandbox --socket PATH` shows one Unix socket, read from the command line each time.
It refuses a path that isn't a socket you own, and the sockets `--check` covers.
The `omp` wrapper uses it for Wyrdleaf once Wyrdleaf has a socket.

## llama-server

llama-server stays as it is, with `LLAMA_SERVER_SLOTS_DEBUG` unset.

## Coding agents with their own sandboxes

Claude Code, Codex and Copilot CLI run unwrapped, each in its own sandbox, on bubblewrap like Hallow's, turned on in a managed settings file that `./install` places root-owned with the `other` circle.
Read from each agent's docs on 2026-12-29 (#376); none has run on a host yet.
Your settings, a project's settings and command-line flags can tighten what these files set, never loosen it:

| Agent       | Managed file                                | Sandbox                                       | Refuses without it     | Never reruns outside                    |
| :---------- | :------------------------------------------ | :-------------------------------------------- | :--------------------- | :-------------------------------------- |
| Claude Code | `/etc/claude-code/managed-settings.json`    | `sandbox.enabled`                             | `failIfUnavailable`    | `allowUnsandboxedCommands: false`       |
| Codex       | `/etc/codex/requirements.toml`              | the `hallow` profile, on Codex's `:workspace` | no fallback of its own | `allowed_approval_policies = ["never"]` |
| Copilot CLI | `/etc/github-copilot/managed-settings.json` | `sandbox.enabled`                             | `failIfUnavailable`    | `allowBypass: false`                    |

- **The secrets `sandbox` hides** are hidden from each agent's commands too: `~/.ssh`, `~/.aws`, `~/.config/gh`, `~/.npmrc`, and the browser profiles in both their old and their XDG folders (`~/.zen`, `~/.config/zen`, `~/.mozilla`, `~/.config/mozilla`), plus `~/.gnupg` and `~/.local/share/keyrings`.
  Firefox 147 moved new Linux profiles to the XDG folders, and Zen is built on Firefox.
  Claude Code's file tools run outside its sandbox, so its `Read` deny rules cover them there.
  Copilot CLI makes a missing path it hides into a folder, so `./install` places an empty `~/.npmrc` where there's none; after that it's yours, for `npm login`.
- **No credentials:** Copilot CLI gets no git or GitHub credential inside (`sandbox.auth.git` and `gh` off), and Codex keeps `.git`, `.codex`, `.agents` and `.aws` read-only.
- **Network:** commands reach only `registry.npmjs.org`, `pypi.org`, `files.pythonhosted.org`, `index.crates.io` and `static.crates.io`, through each agent's proxy.
  GitHub stays off the list, since a command could send anything it reads to an allowed host; fetch from it yourself, or with `sandbox`.
  Each agent reaches its model from its own process, outside the sandbox, so llama-server needs no rule.
- **Writes:** the project and the temporary folders.
- **Updates come from pacman:** `DISABLE_UPDATES=1` for Claude Code, from the managed file's `env`; `check_for_update_on_startup = false` for Codex; `COPILOT_AUTO_UPDATE=false` for Copilot CLI, which has no managed key for it, in `~/.config/environment.d/hallow-agents.conf`.
- **OMP has no sandbox of its own**, and a project's `.omp/config.yml` outranks your global settings, so it stays in Hallow's, as above.

## What it costs

- A tricked agent or a poisoned build can read and change the project, and use the network, but finds none of your keys, tokens or browser data, and can't ask the keyring or the SSH agent for them.
- Commits made inside the sandbox aren't signed and can't be pushed: the signing key and agent aren't there. Sign, push and run cloud commands outside, or with `omp-unsandboxed`.
- herdr's sidebar status and OMP skill don't work for sandboxed OMP: the herdr socket can launch commands outside the sandbox, so it stays hidden. `omp-unsandboxed` keeps them, without the protection.
- A tool that reads config from your home that isn't on the list doesn't see it; adding a path to the list is a reviewed change to `pkgs/sandbox.sh`.
- A project's sandbox home keeps caches between runs, so a poisoned cache entry can reach a later sandboxed build of that project, but never your real home.
- `sandbox --check` runs on a machine: CI's runners restrict the user namespaces bubblewrap needs, so it isn't part of `./scripts/verify`.
- A planted hook or changed git configuration is stopped, and the ways around that are reported when the command ends.
- **The report comes at the end.** Git run outside while the sandbox is still running, including by a prompt that shows git status, can still run something planted. Closing that would need a separate clone for the sandboxed work.
- The project's own files stay writable, so a changed `package.json` script or test still runs when you run it. A diff shows those.
- Inside the sandbox, anything that writes `.git/config` fails: adding a remote, setting upstream, renaming a branch.
- A tool that creates a repository on purpose, such as a project generator, is reported too.
- Finding repositories means walking the folder shown, twice a run. The time for a large `~/Projects` is not measured.
- Each project downloads its own caches, which costs disk and a slower first run. Nothing removes old homes.
- ChatGPT's sign-in is needed once per project in OMP; the local models need none, and the Claude and Gemini keys arrive through the environment. History and sessions are per project too. Existing ones stay in `~/.omp`, for `omp-unsandboxed`.
- `/settings` and saved `/model` choices made in sandboxed OMP don't reach other projects, and may not save at all. In return, a tricked agent can't change your global settings or instructions.
- Sandboxed OMP can still read the sign-in and keys it uses itself.
- A socket shown to a command gives it everything that socket's server offers.
- Each other agent's protection is its vendor's, and differs between them: Claude Code and Copilot CLI show the rest of the filesystem to commands, Codex shows it read-only, and none of them hides a secret this page doesn't name.
- Codex never asks to run a command outside its sandbox, so a command the sandbox blocks fails, with no prompt.
- A tricked agent that gets past its own sandbox can read your keys; its file tools, which run outside the sandbox, are held back only by its deny rules.
