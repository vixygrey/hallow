# ADR-0010: OMP and untrusted builds run in a bubblewrap sandbox that sees only the project and what the tool needs

**Status:** Accepted, superseded in part by [ADR-0013](0013-sandbox-metadata-homes-sockets.md), and amended by [ADR-0015](0015-git-alone.md)
**Date:** 2026-12-15, in UTC
**Refs:** [#286](https://github.com/vixygrey/hallow/issues/286) (item 3); [ADR-0008](0008-host-hardening.md)

## Context

Code that runs as you can read every file you can: `~/.ssh`, `~/.aws`, browser profiles, tokens.
A coding agent tricked by what it reads, or a build that runs a poisoned dependency, is code that runs as you.
#286's other items narrow how such code arrives (cooldowns) and what plain files hold (keys and tokens); this one limits what it can reach once it runs.

[ADR-0008](0008-host-hardening.md) keeps unprivileged user namespaces on, which bubblewrap needs, and doesn't set `dev.tty.legacy_tiocsti`.
With that left on, sandboxed code can push keystrokes into the terminal it was started from, unless the sandbox detaches it from the terminal, which breaks interactive programs such as OMP.

OMP runs inside herdr, which gives it a socket (`HERDR_SOCKET_PATH`) whose interface can open panes and launch commands.
OMP keeps its own sign-ins in `~/.omp`.

## Decision

- **A `sandbox` command**, from the `developer` circle, runs a command in bubblewrap: `sandbox COMMAND [ARGS...]`, for example `sandbox pnpm install` or `sandbox cargo build`.
- **It sees only what it needs** (an allowlist):
  - the project, read-write: the git repository holding the current directory, or the current directory outside one; your home itself is refused;
  - a home of its own, read-write and kept between runs, at `~/.local/share/sandbox/home`, for caches and the tools' state;
  - read-only, from your home: git's, jj's, mise's, pnpm's and uv's settings, and the tools mise, rustup, pnpm and uv installed (`~/.config/{git,jj,mise,pnpm,uv}`, `~/.gitconfig`, `~/.local/share/mise`, `~/.rustup`, `~/.local/bin`, `~/.local/share/pnpm`);
  - read-only, from the system: `/nix/store`, `/etc` (where Home Manager installs your packages), `/run/current-system`, `/bin`, `/usr`, `/sys` and, where it exists, `/lib64`, and the name-service and DNS sockets.
  - Nothing else: no `~/.ssh`, `~/.aws`, browser profiles, `~/.config/gh`, `~/.npmrc` or `~/.cargo/credentials.toml`, and no `$XDG_RUNTIME_DIR`, so no D-Bus, keyring, SSH agent or herdr socket.
- **`--with PATH`** adds one more path under your home, read-write. Only the `omp` wrapper uses it, for `~/.omp`, so builds never see OMP's sign-ins.
- **Plain `omp` is sandboxed**: the `other` circle's `omp` runs `sandbox --with .omp -- omp`. `omp-unsandboxed` runs it without the sandbox, for what needs your keys: signing, pushing, cloud commands.
- **The network is shared**: OMP needs its models (llama-server on `127.0.0.1:8080`, and the cloud fallbacks) and installs need registries. Sandboxed code holds no credentials of yours to send; per-application outbound control is #286's item 4.
- **The environment passes through**, so API keys you export (such as OMP's, from the keyring) reach the command; `SSH_AUTH_SOCK`, `DBUS_SESSION_BUS_ADDRESS`, `XDG_RUNTIME_DIR` and `HERDR_SOCKET_PATH` are removed, since what they point at isn't there.
- **`dev.tty.legacy_tiocsti = 0`** on every host, so no process can push keystrokes into a terminal, and the sandbox can keep OMP's terminal.
- **`sandbox --check`** runs the sandbox and reports, for `~/.ssh`, `~/.aws`, the browser profiles (`~/.zen`, `~/.mozilla`, `~/.config/chromium`), `~/.config/gh`, `~/.npmrc`, `~/.cargo/credentials.toml`, the D-Bus and SSH agent sockets and the herdr socket, whether each exists outside and is hidden inside. It exits 1 if any is visible.

## Consequences

- A tricked agent or a poisoned build can read and change the project, and use the network, but finds none of your keys, tokens or browser data, and can't ask the keyring or the SSH agent for them.
- Commits made inside the sandbox aren't signed and can't be pushed: the signing key and agent aren't there. Sign, push and run cloud commands outside, or with `omp-unsandboxed`.
- herdr's sidebar status and OMP skill don't work for sandboxed OMP: the herdr socket can launch commands outside the sandbox, so it stays hidden. `omp-unsandboxed` keeps them, without the protection.
- A tool that reads config from your home that isn't on the list doesn't see it; adding a path to the list is a reviewed change to `pkgs/sandbox.nix`.
- The project itself is writable, so sandboxed code can still plant something in it, such as a git hook; review changes as you would any contributor's.
- The sandbox's own home keeps caches between runs, so a poisoned cache entry can reach a later sandboxed build, but never your real home.
- `sandbox --check` runs on a machine: CI's runners restrict the user namespaces bubblewrap needs, so it isn't part of `check-flake`.

## Alternatives considered

- **Rootless Podman:** stronger separation, but the project's toolchain must exist in the image too, a second copy to keep in step, and start-up is slower.
- **A virtual machine:** the strongest boundary, but its own OS, memory and disk, and the local models' GPU is hard to share.
- **Hide only known secrets (a denylist):** easier for tools that read stray config, but any secret not on the list stays exposed.
- **Opt-in `sandbox omp`:** nothing changes unless you remember it, so a tricked agent run the usual way is uncontained.
- **Detach the terminal (`--new-session`) instead of setting the sysctl:** contained without a host change, but OMP's interface needs its terminal.
- **Expose the herdr socket:** keeps herdr's integration, but hands sandboxed code a way to run commands outside.
