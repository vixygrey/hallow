# ADR-0013: The sandbox protects repository metadata, reports what it can't protect, and keeps a home per project

**Status:** Accepted, amended by [ADR-0015](0015-git-alone.md)
**Date:** 2026-12-16, in UTC
**Refs:** [#309](https://github.com/vixygrey/hallow/issues/309); supersedes the parts of [ADR-0010](0010-sandbox.md) named below; [vixygrey/wyrdleaf#29](https://github.com/vixygrey/wyrdleaf/issues/29)

## Context

[ADR-0010](0010-sandbox.md) shows sandboxed code its project read-write, and accepts that it can plant something there, "such as a git hook; review changes as you would any contributor's".
A diff doesn't show git's own files, so that review can't catch a hook or a configuration change.
Git runs commands named in those files, outside the sandbox, the next time you or your prompt run git there.

#309 proposed making `.git/hooks` and `.git/config` read-only.
Tests on 2026-12-16 with throwaway repositories, on macOS with git 2.56.1 and jj 0.48.0, found that this is needed but not enough:

- **`.git/commondir` goes around it.** With `.git/config` and `.git/hooks` untouched, adding a `.git/commondir` file that names another folder made `git status` read that folder's configuration and run its `core.fsmonitor` command.
- **A new repository goes around it.** `git init` in a subfolder, with its own `core.fsmonitor`, ran that command when `git status` ran in the subfolder.
- **jj imports configuration from the repository.** jj keeps per-repository settings in `~/.config/jj/repos`, which the sandbox shows read-only. But with `.jj/repo/config-id` removed and a `.jj/repo/config.toml` added, the next `jj log` outside imported that file, aliases that run commands included. It printed a warning.
- **Most git and jj work doesn't need those files.** With them unwritable (through macOS's `sandbox-exec`, not bubblewrap), these worked: git add, commit, rebase, fetch, `switch -c` and `worktree add`, and jj commit, rebase, fetch and bookmarks. `git switch -c NAME origin/main` made the branch but exited 1, because it couldn't record tracking; `--no-track` works. `git branch -m` fails partway. `git branch -d` deletes, with an error printed.

Not tested: bubblewrap itself. On Linux a mount point can't be renamed, but a folder that contains one can, so `.git` could be moved aside and replaced unless it is a mount point too.

Two more facts bear on #309:

- **llama-server's `/slots` doesn't return prompts by default.** Read from llama.cpp v1.1.1, the version `flake.lock` pins: prompt and generated text are included only when `LLAMA_SERVER_SLOTS_DEBUG` is set, which Hallow doesn't set. Token counts and sampling settings are included. Not tested on a running server.
- **OMP keeps everything in `~/.omp`.** Seen in OMP 19.7.0 on macOS, while Hallow pins 19.4.11: sign-ins are in `agent/agent.db`, prompts from every project in `agent/history.db`, and transcripts in `agent/sessions`.

## Decision

The aim: sandboxed code can't change what git or jj runs outside without either being stopped or being reported.

**Repository metadata.**
For every repository in the folder shown:

- The repository folder, each folder between it and the folder shown, `.git`, and `.jj` are mount points, so none can be moved aside and replaced.
- `.git/config`, `.git/config.worktree`, `.git/hooks`, the same files of submodules under `.git/modules`, and `.jj/repo/config-id` are read-only.
- The rest of `.git` and `.jj` stays writable, so commits, branches and rebases work.

**A report for what mounts can't stop.**
`sandbox` records these files before the command starts and compares them when it ends: each repository's metadata above, `commondir`, `.jj/repo/config.toml`, and any `.git` or `.jj` that is new, changed in kind, or gone.
It names every difference, with what to check, and exits 1.
The record is kept outside the sandbox, in `~/.local/state/hallow/sandbox`, so a run that was killed is compared when `sandbox` next starts there.
It reports; it never deletes or repairs.

**The folder shown** is still the git repository holding the current directory, or the current directory outside one.
Starting in a folder of repositories, such as `~/Projects`, shows all of them.

**A home per project** replaces ADR-0010's single home: `~/.local/share/sandbox/homes/<folder name>-<hash of its path>`.
A folder of repositories is one project, with one home.
ClamAV's weekly scan covers `homes`.

**OMP's settings are shared, and its state is per project.**

- One copy of each global file, in `~/.omp/agent`, is shown read-only to every project: `config.yml`, `models.yml`, `APPEND_SYSTEM.md`, `AGENTS.md`, and the `themes`, `skills` and `extensions` folders, where they exist.
  Nothing is copied per project, so nothing has to be kept in sync.
  You change them outside the sandbox: in Hallow for the files it manages, otherwise by editing them or with `omp-unsandboxed`.
- Everything else OMP writes, including sign-ins, prompt history and transcripts, goes in the project's own sandbox home.
  Sandboxed OMP sees nothing else in `~/.omp`.
- A project's own `AGENTS.md` is part of the project, so it stays writable and its changes show in a diff.
- How `config.yml` is shared depends on a test with the OMP version Hallow pins: shown read-only in place, or, if OMP can't run that way, passed with its `--config` option, which loads an extra settings file for one run.
- `--with`, which existed only to show `~/.omp`, is removed.

**`sandbox --socket PATH`** shows one Unix socket, read from the command line each time.
It refuses a path that isn't a socket you own, and the sockets `--check` covers.
The `omp` wrapper uses it for Wyrdleaf once Wyrdleaf has a socket.

**`sandbox --check`** also covers `$XDG_RUNTIME_DIR/briarcrypt`.

**llama-server** stays as it is, with `LLAMA_SERVER_SLOTS_DEBUG` unset.

Everything else in ADR-0010 stands.

## Consequences

- A planted hook or changed git configuration is stopped, and the ways around that are reported when the command ends.
- **The report comes at the end.** Git or jj run outside while the sandbox is still running, including by a prompt that shows git status, can still run something planted. Closing that needs a separate clone (below).
- The project's own files stay writable, so a changed `package.json` script or test still runs when you run it. A diff shows those.
- Inside the sandbox, anything that writes `.git/config` fails: adding a remote, setting upstream, renaming a branch.
- A tool that creates a repository on purpose, such as a project generator, is reported too.
- Finding repositories means walking the folder shown, twice a run. The time for a large `~/Projects` is not measured.
- Each project downloads its own caches, which costs disk and a slower first run. Nothing removes old homes.
- ChatGPT's sign-in is needed once per project in OMP; the local models need none, and the Claude and Gemini keys arrive through the environment. History and sessions are per project too. Existing ones stay in `~/.omp`, for `omp-unsandboxed`.
- `/settings` and saved `/model` choices made in sandboxed OMP don't reach other projects, and may not save at all. In return, a tricked agent can't change your global settings or instructions.
- Sandboxed OMP can still read the sign-in and keys it uses itself.
- A socket shown to a command gives it everything that socket's server offers.

This is accepted but not built yet: until #309's changes land, the sandbox works as ADR-0010 describes.
Before each change lands, `dev-laptop` must show, for the parts it builds, that each bypass above is stopped or reported under bubblewrap, that the git and jj commands above still work, and that OMP starts and works with its shared files read-only.

## Alternatives considered

- **Only `.git/config` and `.git/hooks` read-only, as #309 first said:** smallest, but the tests above go around it with one file.
- **Work in a separate clone, and fetch the result:** the strongest. Fetching from a clone with a hostile configuration ran nothing in the test. But you would no longer edit the same files as the agent, and work across repositories would need a clone of each.
- **All of `.git` and `.jj` read-only:** simpler, but agents couldn't commit, and a new repository in a subfolder would still get through.
- **The report alone:** no git command would fail, but a planted hook would work until the run ends.
- **A copy of OMP's `config.yml` in each project's home:** `/settings` would save inside the sandbox, but the copies would drift apart.
- **Keep sharing all of `~/.omp`:** one sign-in and one history, but a tricked agent in one project can read every project's prompts and transcripts.
