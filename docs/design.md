# Design

How Hallow's hosts, desktop, sandbox, and flake inputs are set up, in detail.
The [decision records](decisions/README.md) say what was chosen and why; this page is the reference they point to.
Each section names its record.

## Desktop

The [desktop](decisions/desktop.md) decision.

### On CachyOS

Ryoku owns the desktop and `~/.config/ryoku`.
`./install` places Hallow's files in your home, lists them in `~/.local/state/hallow/manifest`, and removes one Hallow stops shipping, as it does for the system files.
How each kind of file goes in, as Ryoku 2.0.4's source and `ryoku owner` describe it:

- **Files Ryoku doesn't ship** are copied in place: bat's config and Estate theme, btop's Estate theme, Helix's config and theme, vivid's theme, yazi's `theme.toml`, the Starship layout `starship/layouts/estate.toml`, `~/Desktop/helix-guide.md`, and, with the other circle, Lazydocker's and Trippy's configs.
  bat's cache is rebuilt when its theme changes.
- **Files Ryoku lays on every update** get Hallow's fork in `~/.config/ryoku/user_edits/`, laid by `ryoku materialize`: `btop/btop.conf`, `yazi/yazi.toml`, and `pip/pip.conf`, which leaves out Ryoku's `break-system-packages`, so pip refuses to write beside pacman's Python packages.
- **Kitty:** Hallow's settings and colours go in `kitty/user.conf`, which Ryoku's `kitty.conf` includes last.
- **`LS_COLORS`**, from vivid's Estate theme, goes in `~/.config/environment.d/hallow.conf`, and reaches programs from your next login.
- **The Estate colours** become a Ryoku colour theme in `~/.local/share/ryoku/themes/estate/`, generated from `theme/palette.json` and selected with `ryoku-shell theme estate`; Ryoku's palette engine paints them into everything it themes.
- **The Estate rice**, in `~/.config/ryoku/rices/estate/`, carries fixed colours, the fonts, the window look, the touchpad settings and Hallow's Fastfetch readout, and `./install` applies it with `ryoku-hub rice apply estate input env apps`.
  Its env and apps layers replace those lists whole, so `./install` writes them as your current Hub entries with only `EDITOR` and `VISUAL` (`hx`) and the editor app (`kitty -e hx`) added or changed.
  Ryoku ignores a failed copy of the Fastfetch config, so `./install` checks it.
- **Seeds** Ryoku hands to you once, `fastfetch/config.jsonc` and `starship.toml`, Hallow never writes: the rice fills in the first, and `ryoku-hub starship set estate` the second, both with fixed palettes.
- **Yazi** is off in the palette engine's per-app list (`ryoku-hub matugen set`, which merges), so Hallow's yazi theme stays.
- **Vault:** `ryoku vault unwire`, once; Ryoku records the opt-out, and neither `ryoku update` nor `ryoku doctor` wires it again.
- **Keyring:** `ryoku keyring set unlock-on-login`, which needs SDDM autologin off; `./install` stops if it's on.

- **Install cooldowns** (developer circle): pnpm's and uv's settings are placed as on NixOS, and npm's two variables, `PNPM_HOME`, `UV_TOOL_BIN_DIR` and pnpm's folder on PATH go in `~/.config/environment.d/hallow-developer.conf`; Ryoku already sets `GOBIN`, `CARGO_INSTALL_ROOT` and `~/.local/bin` on PATH.

#### What it costs

- The keyring and the look talk to Ryoku's running desktop, so outside a Ryoku session `./install` leaves them for a run from the desktop, and says so.
- The look is applied again only when its inputs change (`~/.local/state/hallow/look` keeps what it was last applied from), so Hub changes stay until then, and that run replaces those the rice carries.
- Neither `ryoku update` nor `ryoku doctor` re-applies or resets the rice, the theme, the Starship layout, the Fastfetch config or the per-app list; selecting the `estate` theme keeps doctor's one-time wallpaper migration away.
- Hallow depends on `user_edits`, `ryoku materialize`, the rice format and `ryoku-hub rice apply`, `ryoku-hub matugen set`, the Starship and Fastfetch commands, `ryoku-shell theme`, `ryoku vault unwire` and `ryoku keyring set`.
- That `environment.d` reaches the programs Hyprland starts is read from systemd's docs, not yet checked on `dev-laptop`.
- The Fastfetch readout shows the system's own small logo, so NixOS's on NixOS and CachyOS's on CachyOS.

### On NixOS, until the cut-over

- **The desktop is Noctalia on Hyprland, on every host.** Ryoku leaves `flake.nix`, `flake.lock` and every module.
- **Packages come from nixpkgs:** Noctalia, Noctalia Greeter and Hyprland, moved by lock updates like every other package.
  An upstream flake replaces a nixpkgs package only through its own issue, when a fix can't wait.
- **Home Manager writes every desktop file directly:** the Hyprland config through `wayland.windowManager.hyprland`, and Noctalia's settings through `programs.noctalia`, with `checkConfig` left on.
  Nothing else owns a file Hallow writes, so the `user_edits` copy step, the Estate rice, the Starship layout and `estate-look` go.
- **Every colour comes from `theme/palette.json`** ([palette](decisions/palette.md)).
  Nix generates the Estate palette for Noctalia and the greeter from it, through `estate/palette.nix`, and Noctalia selects it as its custom palette.
  Hyprland's borders and GTK's named colours come from the same file; kitty, yazi, btop, Starship, Fastfetch and the rest keep their hand-drawn sigils, which `./scripts/check-palette` holds to it.
  Qt apps follow the GTK theme.
- **Noctalia's runtime templates stay off** (`enable_builtin_templates = false`), so nothing but Home Manager writes app colours.
- **Login goes through greetd and Noctalia Greeter**, in place of Ryoku's SDDM theme; Noctalia's lock screen replaces qylock.
- **Machines still don't update their own inputs** ([flake-lock](decisions/flake-lock.md)). With Ryoku gone, no input is pinned to a commit, and `nix flake update` again moves every input; the weekly lock update (#311) needs no special case.

#### What it costs

- Hallow owns its whole desktop: keybindings, window rules, animations, the bar's layout and the lock screen are Hallow's to write and keep, where Ryoku provided them before.
- A change to a desktop file reaches the machine at the next switch, with no login-time service and no second owner to undo it.
- The Estate look no longer depends on Ryoku commands, and the folders Ryoku owned (`~/.config/ryoku`) are no longer touched.
- Noctalia's settings panel still works, and its changes stay until the next switch replaces the settings file.
- **Upgrades:** a renamed or removed Noctalia setting fails the build, not the desktop, as long as `checkConfig` does what its docs say; that is checked on `dev-laptop` before this lands.
- nixpkgs trails Noctalia's releases (5.6.0 against 5.8.0 on 2026-12-18), so its fixes arrive later than upstream's.
- One compositor everywhere means one config, and `dev-laptop` tests what `gaming` runs.
- Wallpaper-driven colours go: Noctalia could derive a palette from the wallpaper, but Hallow's palette is always Estate.
- Zen no longer follows Estate: Ryoku's palette bridge extension went with Ryoku, so Zen shows its own theme until Hallow gives it one (#334).
- Ryoku's extra packages go with it, unless Hallow installs them itself: Nautilus, mpv, Docker, QEMU and the shell tools stay; system-wide Node, Python, uv and gcc, `gh`, fish, neovim and Ryoku's extra fonts and cursor themes don't.
- **Existing machines** keep Ryoku's leftovers after the switch: `~/.config/ryoku`, the files Ryoku materialized into `~/.config`, and Ryoku's state.

## Sandbox

The [sandbox](decisions/sandbox.md) decision.
Git is the only version control tool on the hosts, so the sandbox shows and protects git's files alone.

### What it shows

- **A `sandbox` command**, from the `developer` circle, runs a command in bubblewrap: `sandbox COMMAND [ARGS...]`, for example `sandbox pnpm install` or `sandbox cargo build`.
- **It sees only what it needs** (an allowlist):
  - the project, read-write: the git repository holding the current directory, or the current directory outside one; your home itself is refused;
  - a home of its own for the project, read-write and kept between runs, for caches and the tools' state ([below](#a-home-per-project));
  - read-only, from your home: git's, mise's, pnpm's and uv's settings, and the tools mise, rustup, pnpm and uv installed (`~/.config/{git,mise,pnpm,uv}`, `~/.gitconfig`, `~/.local/share/mise`, `~/.rustup`, `~/.local/bin`, `~/.local/share/pnpm`);
  - read-only, from the system: `/etc`, `/bin`, `/usr`, `/sys`, the name-service and DNS sockets, and, where they exist, NixOS's `/nix/store` and `/run/current-system` (where Home Manager installs your packages) or CachyOS's `/sbin`, `/lib` and `/lib64`, which link into `/usr`; CachyOS's `/opt`, where some AUR apps live, stays hidden.
  - Nothing else: no `~/.ssh`, `~/.aws`, browser profiles, `~/.config/gh`, `~/.npmrc` or `~/.cargo/credentials.toml`, and no `$XDG_RUNTIME_DIR`, so no D-Bus, keyring, SSH agent or herdr socket.
- **Plain `omp` is sandboxed**: the `other` circle's `omp` runs OMP in the sandbox, with its settings and state as [below](#omps-settings-and-state). `omp-unsandboxed` runs it without the sandbox, for what needs your keys: signing, pushing, cloud commands.
- **On CachyOS**, `./install` places `pkgs/sandbox.sh` as `/usr/local/bin/sandbox` (developer circle), and the `omp` and `omp-unsandboxed` wrappers beside it (other circle), root-owned, so nothing running as you can swap them.
  OMP itself is the AUR's `oh-my-pi-bin`, at `/usr/bin/omp`, which `/usr/local/bin` comes before on PATH; Ryoku's own OMP download stays off, since it would land in `~/.local/bin`, ahead of both.
  `./install` writes `~/.omp/agent/config.yml` only where there's none, and places `models.yml`, `APPEND_SYSTEM.md` and the Estate theme like Hallow's other files.
- **The network is shared**: OMP needs its models (llama-server on `127.0.0.1:8080`, and the cloud fallbacks) and installs need registries. Sandboxed code holds no credentials of yours to send; Hallow doesn't filter outbound traffic ([host-hardening](decisions/host-hardening.md)).
- **The environment passes through**, so API keys you export (such as OMP's, from the keyring) reach the command; `SSH_AUTH_SOCK`, `DBUS_SESSION_BUS_ADDRESS`, `XDG_RUNTIME_DIR` and `HERDR_SOCKET_PATH` are removed, since what they point at isn't there.
- **`dev.tty.legacy_tiocsti = 0`** on every host, so no process can push keystrokes into a terminal, and the sandbox can keep OMP's terminal.
- **`sandbox --check`** runs the sandbox and reports, for `~/.ssh`, `~/.aws`, the browser profiles (`~/.zen`, `~/.mozilla`, `~/.config/chromium`), `~/.config/gh`, `~/.npmrc`, `~/.cargo/credentials.toml`, the D-Bus and SSH agent sockets, the herdr socket and `$XDG_RUNTIME_DIR/briarcrypt`, whether each exists outside and is hidden inside. It exits 1 if any is visible.

### What it guards against

Git runs commands named in its own files, outside the sandbox, the next time you or your prompt run git there, and a diff doesn't show those files.
Tests on 2026-12-16 with throwaway repositories, on macOS with git 2.56.1, found that making `.git/config` and `.git/hooks` read-only is needed but not enough:

- **`.git/commondir` goes around it.** With `.git/config` and `.git/hooks` untouched, adding a `.git/commondir` file that names another folder made `git status` read that folder's configuration and run its `core.fsmonitor` command.
- **A new repository goes around it.** `git init` in a subfolder, with its own `core.fsmonitor`, ran that command when `git status` ran in the subfolder.
- **Most git work doesn't need those files.** With them unwritable (through macOS's `sandbox-exec`, not bubblewrap), these worked: git add, commit, rebase, fetch, `switch -c` and `worktree add`. `git switch -c NAME origin/main` made the branch but exited 1, because it couldn't record tracking; `--no-track` works. `git branch -m` fails partway. `git branch -d` deletes, with an error printed.

On Linux a mount point can't be renamed, but a folder that contains one can, so `.git` could be moved aside and replaced unless it is a mount point too.
`./scripts/check-sandbox` shows, on a machine, that each of these is stopped or reported under bubblewrap.

### Repository metadata

For every repository in the folder shown:

- The repository folder, each folder between it and the folder shown, and `.git` are mount points, so none can be moved aside and replaced.
- `.git/config`, `.git/config.worktree`, `.git/hooks`, and the same files of submodules under `.git/modules` are read-only.
- The rest of `.git` stays writable, so commits, branches and rebases work.

### A report for what mounts can't stop

`sandbox` records these files before the command starts and compares them when it ends: each repository's metadata above, `commondir`, and any `.git` that is new, changed in kind, or gone.
It names every difference, with what to check, and exits 1.
The record is kept outside the sandbox, in `~/.local/state/hallow/sandbox`, so a run that was killed is compared when `sandbox` next starts there.
It reports; it never deletes or repairs.

### The folder shown

The folder shown is the git repository holding the current directory, or the current directory outside one.
Starting in a folder of repositories, such as `~/Projects`, shows all of them.

### A home per project

Each project's sandbox home is `~/.local/share/sandbox/homes/<folder name>-<hash of its path>`.
A folder of repositories is one project, with one home.
ClamAV's weekly scan covers `homes`.

### OMP's settings and state

- One copy of each global file, in `~/.omp/agent`, is shown read-only to every project: `config.yml`, `models.yml`, `APPEND_SYSTEM.md`, `AGENTS.md`, and the `themes`, `skills` and `extensions` folders, where they exist.
  Nothing is copied per project, so nothing has to be kept in sync.
  You change them outside the sandbox: in Hallow for the files it manages, otherwise by editing them or with `omp-unsandboxed`.
- Everything else OMP writes, including sign-ins, prompt history and transcripts, goes in the project's own sandbox home.
  Sandboxed OMP sees nothing else in `~/.omp`.
- A project's own `AGENTS.md` is part of the project, so it stays writable and its changes show in a diff.
- How `config.yml` is shared depends on a test with the OMP version Hallow pins: shown read-only in place, or, if OMP can't run that way, passed with its `--config` option, which loads an extra settings file for one run.

### Sockets

`sandbox --socket PATH` shows one Unix socket, read from the command line each time.
It refuses a path that isn't a socket you own, and the sockets `--check` covers.
The `omp` wrapper uses it for Wyrdleaf once Wyrdleaf has a socket.

### llama-server

llama-server stays as it is, with `LLAMA_SERVER_SLOTS_DEBUG` unset.

### What it costs

- A tricked agent or a poisoned build can read and change the project, and use the network, but finds none of your keys, tokens or browser data, and can't ask the keyring or the SSH agent for them.
- Commits made inside the sandbox aren't signed and can't be pushed: the signing key and agent aren't there. Sign, push and run cloud commands outside, or with `omp-unsandboxed`.
- herdr's sidebar status and OMP skill don't work for sandboxed OMP: the herdr socket can launch commands outside the sandbox, so it stays hidden. `omp-unsandboxed` keeps them, without the protection.
- A tool that reads config from your home that isn't on the list doesn't see it; adding a path to the list is a reviewed change to `pkgs/sandbox.sh`.
- A project's sandbox home keeps caches between runs, so a poisoned cache entry can reach a later sandboxed build of that project, but never your real home.
- `sandbox --check` runs on a machine: CI's runners restrict the user namespaces bubblewrap needs, so it isn't part of `check-flake`.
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

## Host hardening

The [host-hardening](decisions/host-hardening.md) decision.

On NixOS, everything below lives in `modules/common.nix`, so every host gets it.

- `networking.nftables.enable = true` and `networking.firewall.enable = true`: a default-deny inbound firewall on the nftables backend.
  Loopback, established and related traffic, and DHCP clients are allowed by the firewall module itself.
  ICMP echo is not allowed.
- `networking.firewall.trustedInterfaces = [ "docker0" "podman0" "cni-podman0" ]`, so Docker and rootless Podman keep forwarding with the firewall on.
- `boot.kernel.sysctl`: `kernel.dmesg_restrict = 1`, `kernel.yama.ptrace_scope = 2`, `kernel.unprivileged_bpf_disabled = 1`, `net.core.bpf_jit_harden = 2`, `kernel.kexec_load_disabled = 1`.
- `boot.kernelParams`: `slab_nomerge`, `init_on_alloc=1`, `init_on_free=1`, `page_alloc.shuffle=1`, `vsyscall=none`.
- `services.journald.settings.Journal`: `SystemMaxUse = "1G"`, `SystemMaxFileSize = "100M"`, `MaxFileSec = "1month"`, `RateLimitIntervalSec = "30s"`, `RateLimitBurst = 1000`.
- `systemd.coredump.settings.Coredump`: `Storage = "external"`, `ProcessSizeMax = "2G"`.

### On CachyOS

`./install` places the same settings as files from `system/base/`, which mirrors the root of the file system, and lists each in `/var/lib/hallow/manifest`.
A circle's own system files are in `system/<circle>/`, placed only on the hosts that turn it on; a file keeps its executable bit, and is owned by root.

- `/etc/hallow/firewall.nft`, loaded by `/etc/systemd/system/hallow-firewall.service`: `table inet hallow`, the same default-deny inbound firewall, plus TCP and UDP port 53317 for LocalSend.
  It never flushes the ruleset, so Ryoku's `ryoku_kill_switch` table and the container runtimes' tables work beside it.
- `/etc/sysctl.d/99-hallow.conf`: the sysctl settings above, and `dev.tty.legacy_tiocsti = 0` (the [sandbox](#sandbox)).
- A `KERNEL_CMDLINE[default]+=` line of `/etc/default/limine` with the kernel parameters above, after the comment line `# hallow: ./install manages the next line`; `./install` runs `limine-mkinitcpio` when it changes.
  The mark has a line of its own because `limine-entry-tool` reads no comment at the end of a line, and copies one onto the kernel command line, where the initramfs stops reading at its `#`, before `root=` (#357).
- `/etc/systemd/journald.conf.d/99-hallow.conf` and `/etc/systemd/coredump.conf.d/99-hallow.conf`: the journal and coredump limits above.
- To verify on a machine: `sudo nft list table inet hallow`, `systemctl status hallow-firewall.service`, `grep hallow /etc/default/limine`, `cat /proc/cmdline`, and the sysctl, `journalctl --disk-usage` and `coredumpctl list` checks below.
- `./scripts/check-system` (CI's system job) parses the firewall with `nft`, verifies the unit, and checks every sysctl key exists in the kernel; `./scripts/check-install` checks what the installer writes and reloads.
- The firewall's input chain accepts loopback, established and related traffic, ICMPv6 except redirects, node information queries and ping, DHCPv6 replies, and the container bridges `docker0`, `podman0` and `cni-podman0`.
  Ryoku's receiver asks before accepting each LocalSend transfer.
  Stopping the unit removes only Hallow's table; Arch's `nftables.service`, which flushes every table when it stops, stays off.
- CachyOS-Settings' `kernel.kptr_restrict = 2` and `kernel.unprivileged_userns_clone = 1` stay; the sandbox and rootless Podman need user namespaces.
- `/etc/default/limine` is the only file `limine-entry-tool` reads the kernel line from. Ryoku rewrites only its own `quiet splash` line there, and rebuilds the boot entries with `limine-mkinitcpio`, as `./install` does.
- The journal file sorts after CachyOS's `00-journal-size.conf`, so it replaces CachyOS's 50M; CachyOS's three-day coredump cleanup stays.
- `./install` removes a file listed in the manifest that Hallow no longer ships, and runs only the reload a changed file needs.
- Deliberately not set: AppArmor, locked kernel modules, a protected kernel image, auditd, KDE Connect's ports, and outbound filtering ([host-hardening](decisions/host-hardening.md)).

### ClamAV, on CachyOS

The weekly scan the README describes comes with the `security` circle, so with the dev hosts, from the files in `system/security/`.

- Arch's `clamav` package brings the daemon and its signature updates: `./install` enables `clamav-daemon.socket` and `clamav-freshclam.service`, which checks for new signatures every two hours, Arch's default, where NixOS checked hourly.
- The scan is `hallow-clamdscan@<you>.service`, run by its timer at noon on Sundays, or at the next start if the machine was off, with the same folders and rules as on NixOS; the folder list is in `/usr/local/lib/hallow/clamdscan`.
  A folder that doesn't exist is skipped, where NixOS created each one.
- The daemon's socket waits for the first signatures, so on a new machine the first scan comes after freshclam has fetched them.
- Read the last scan with `journalctl -u 'hallow-clamdscan@*' -n 50`.

### Containers and Trippy, on CachyOS

- **Docker**, with the `developer` circle: `docker`, `docker-buildx` and `docker-compose`, started by `docker.socket` when something first uses it, never at boot. You aren't in the `docker` group, so `docker` needs sudo, as on NixOS.
- **Podman**, with the `other` circle: rootless `podman` and `podman-compose`, with `aardvark-dns` for names between containers. `/etc/containers/networks/podman.json` is the default network with DNS on, the file NixOS writes; rootless Podman keeps its own default network, which whether names resolve on is checked on `dev-laptop`.
- **Trippy**: `./install`, and `/etc/pacman.d/hooks/hallow-trippy.hook` after each upgrade, give `/usr/bin/trip` the raw-socket capability (`cap_net_raw`), as NixOS's wrapper does, so it never runs as root. Like the wrapper, that lets anyone on the machine trace.

### Local models, on CachyOS

The `ai` circle's models work as on NixOS, from the files in `system/ai/`:

- `/usr/local/bin/hallow-fetch-models` fetches each model into `~/models`, pinned to a revision of its Hugging Face repository; `llama-models.service` runs it at login, and `llama-server.service` serves the models on `127.0.0.1:8080`. Both are user units in `/etc/systemd/user/`, enabled for you.
- `~/.config/llama.cpp/models.ini` is the presets with your home's path filled in; llama-server restarts when they change.
- `/etc/systemd/system/user@.service.d/hallow-memlock.conf` lets your user manager give llama-server unlimited locked memory, from your next login.
- A host's `HALLOW_GTT_GIB` (48 on both dev hosts) puts `ttm.pages_limit` and `ttm.page_pool_size` on Hallow's kernel line: how much RAM the GPU may map, a ceiling rather than a reservation.

### Deliberately not set

- No `security.apparmor.enable`, `security.lockKernelModules`, `security.protectKernelImage`, `security.forcePageTableIsolation`, `security.allowSimultaneousMultithreading`, or auditd: they risk breaking GPU module loading, games, or suspend on daily-driver machines, or cost more than they return.
- `security.allowUserNamespaces` stays true: rootless Podman and the Chromium sandbox need it.
- No logind `IdleAction`: `ryoku-idle` owns idle, lock, screen-off and suspend, and a systemd-level action would race it.
- No KDE Connect ports (UDP/TCP 1714-1764): the Phone feature is not used.
- No hibernate anywhere: `services.upower.criticalPowerAction` is pinned to `PowerOff` (#281).
- `kernel.perf_event_paranoid` is not set.

### Outbound traffic

- **Hallow doesn't enable OpenSnitch** on any host, and outbound traffic stays open, as the host-hardening decision says.
- **Credentials are kept from untrusted code by the sandbox** (the sandbox decision), and from plain files by the README's Keeping secrets section, not by blocking where code connects.

### What it costs

- Inbound traffic is dropped by default on every host.
- Anything reachable from the LAN must be named deliberately, in `allowedTCPPorts` or `allowedUDPPorts`.
- The container bridges are trusted, so traffic from containers is accepted.
- To verify on a machine: `sudo nft list ruleset`, `sysctl kernel.dmesg_restrict kernel.yama.ptrace_scope kernel.unprivileged_bpf_disabled net.core.bpf_jit_harden kernel.kexec_load_disabled`, `journalctl --disk-usage`, `coredumpctl list`.
- `init_on_alloc`, `init_on_free` and `slab_nomerge` add a small allocation and memory cost; not benchmarked on these hosts.
- The changes reach a machine with `nh os switch`, like everything else.

## Package sources

The [package-sources](decisions/package-sources.md) decision, in full.

- Repository packages are listed one per line in `packages/<circle>.txt`, and installed with `pacman -S --needed`.
- The installer never upgrades the system: it refuses to run while `checkupdates` reports pending updates, so no install is a partial upgrade.
- AUR packages are installed only by name from `packages/aur/<circle>.txt`, each with a comment saying why, through `yay -S --aur --needed`.
- A name joins an AUR list only when the official and CachyOS repositories lack it, its AUR package is maintained and not flagged out of date, and its PKGBUILD is read in the pull request that adds it.
- An AUR package that a listed one depends on is listed too, in the same circle, so `yay` never pulls in an AUR package nobody read.
- Anything else gets `pkgbuilds/<name>/PKGBUILD`, pinned to an upstream release by sha256 and listed in `packages/pkgbuilds/<circle>.txt`.
  `makepkg` builds it as the user, never as root, and the installer rebuilds it whenever the installed version isn't the one the PKGBUILD builds.
- A PKGBUILD of Hallow's own downloads nothing during its build: every source it needs is in its `source` array, with a sha256.
- Nothing is installed by a download script, `curl | sh`, Flatpak, or Ryoku's download-only apps.
- An unfree package carries a comment in its list saying why it is there.
- CI's Packages workflow fails a repository name that neither the official repositories nor CachyOS's have, an AUR name that is missing, orphaned, flagged out of date, in the repositories, or depends on an unlisted AUR package, and a PKGBUILD that doesn't build, whose sha256 doesn't match, or that `namcap` finds errors in.
  It runs when a list or a PKGBUILD changes, and weekly.

## Flake inputs

The [flake-lock](decisions/flake-lock.md) decision.

- **`flake.lock` is on `main`**, first the one `dev-laptop` booted with.
- **Inputs change only through a pull request** that changes `flake.lock`, made with `nix flake update` (or `nix flake update <input>`) on a branch.
  CI evaluates every host against it, and it lands like any other change (Muniment's [landing](https://github.com/vixygrey/muniment/blob/main/docs/decisions/landing.md)).
- **CI refuses an incomplete or stale lock:** `scripts/check-flake` passes `--no-update-lock-file`, so a lock missing an input, or not matching `flake.nix`, fails instead of being re-resolved for that run.
- **Machines don't update their own inputs.**
  `nh os switch` builds what `main`'s lock says, and `git pull --rebase` brings new locks.
  `nix flake update` and `ryoku update` on a machine would rewrite the tracked lock, and the next pull would conflict.
- **Install no longer locks inputs:** the clone brings the lock, so the first build has nothing to write, and README step 6's lock command goes.

### Lock updates

- `.github/workflows/flake-update.yml` runs at 05:00 America/Chicago on Sundays and Wednesdays, updates every input, and opens or updates one pull request from `build/flake-lock` with its built-in token.
- Its commit is unsigned, so `main`'s ruleset no longer requires signed commits. People still sign theirs (AGENTS.md).
- The maintainer closes and reopens that pull request to run CI, and merges it like any other.

- GitHub no longer refuses an unsigned commit on `main` from anyone; the maintainer, who alone merges, checks for one in review.
- Each lock update takes one extra click to start CI.
- The built-in token can open the pull request only while **Settings → Actions → General → Workflow permissions → Allow GitHub Actions to create and approve pull requests** is on; with it off, the workflow pushes `build/flake-lock` and then fails.
- This is Hallow's alone; other rooms in the estate keep their own rules.

## Palette

The [palette](decisions/palette.md) decision.

- **`theme/palette.json` is generated**, by `gildframe paint json`, and committed. It is never edited by hand; a colour changes in `estate.kdl` first.
- **`theme/gildframe.rev` pins the Gildframe commit** to check against. Gildframe isn't installed on any host: it is a check, not an app.
- **`scripts/check-gildframe` fetches Gildframe at that commit, builds it with `cargo build --locked`**, with the Rust release Gildframe's own `rust-toolchain.toml` names, and runs `gildframe paint json --check theme/palette.json`, so CI's `palette` job fails when the committed file drifts from `estate.kdl`.
  It needs git, jq and rustup, and keeps one build for each commit in `~/.cache/hallow/gildframe`, which CI caches.
- **Until the cut-over in #347, Gildframe is also a flake input** (`flake = false`), which `scripts/check-flake` builds with `rustPackages_1_100` for the same check in the `nix` job. `check-gildframe` fails when `flake.lock` and `theme/gildframe.rev` pin different commits, and `scripts/update-lock` writes both.
- **`scripts/check-palette` loses its exception list**: white, black and the five tints are palette colours now.
- The pin follows Gildframe's `main`: the lock update moves it with `flake.lock`, twice a week.
