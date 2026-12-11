# The consecration

Walk through this before the first binding (`--bind` / `--apply`) on any Ryoku machine. It is the
ground you prepare by hand before Hallow casts anything. Hallow does none of it for you: it does
not choose partitions, mount points, power policy, backup locations, or credentials.

Keep the machine's decision record and its unredacted evidence outside this repository, in a
private book of your own. Never commit host names, drive serials, repository URLs, passwords,
recovery material, credentials, or command output that contains them.

## 1. Firmware, boot, and encryption: the foundation stones

Before writing data:

1. Record the current firmware or BIOS version and whether an update is required according to the
   hardware vendor's guidance.
2. Follow Ryoku's [installation guide](https://ryoku.dev) (the CachyOS edition ISO, or the
   [existing-CachyOS one-liner](https://github.com/Ryoku-dev/ryoku/blob/main/docs/install-without-iso.md#existing-cachyos)),
   including its current Secure Boot guidance. Do not copy changing installer steps or recovery
   material into this repository.
3. Record the encryption decision for every internal storage device. Ryoku's installer configures
   encrypted Btrfs with automatic snapper/snap-pac snapshots unless turned off; Hallow does not
   create, modify, or unlock encrypted volumes itself.
4. Ryoku ships `power-profiles-daemon` by default; use it for the machine's power profile. Do not
   add a competing power-tuning daemon without a separate, reviewed decision.
5. On an AMD APU system with a large unified-memory pool (for example, a Framework Desktop's
   Ryzen AI Max), raising the GTT/TTM limits lets Vulkan address more of system RAM as VRAM for
   local inference. This is a kernel command-line change, not something `./setup.sh` touches:
   - The parameters: `amdgpu.gttsize=<MiB>` and `ttm.pages_limit=<4KiB pages>`. Size both to the
     fraction of total RAM you want reservable as GPU memory (for example, on a 64 GiB machine,
     `amdgpu.gttsize=57344 ttm.pages_limit=14680064` reserves roughly 56 GiB); do not reserve more
     than the system needs to keep running.
   - Ryoku's CachyOS edition boots Limine. CachyOS's own `limine-entry-tool` regenerates
     `/boot/limine.conf` (or `/boot/efi/limine.conf`) from live `/proc/cmdline` state unless
     `/etc/default/limine` exists; editing `/boot/limine.conf` directly gets silently overwritten
     on the next kernel/initramfs rebuild. Create or edit `/etc/default/limine` and **append** with
     `KERNEL_CMDLINE[default]+="amdgpu.gttsize=57344 ttm.pages_limit=14680064"` (`+=`, not `=`, or
     you will drop the existing `root=`/`rootflags=`/etc. parameters), then run
     `sudo limine-update`. Follow
     [CachyOS's current boot-manager documentation](https://wiki.cachyos.org/configuration/boot_manager_configuration/)
     for the exact procedure on your installed version, and verify with
     `cat /boot/limine.conf | grep cmdline` before rebooting.
   - After reboot, confirm with `dmesg | grep -i gtt`. Record the chosen values in the private
     decision record; reverting requires removing the line from `/etc/default/limine` and rerunning
     `sudo limine-update`.

## 2. The storage record

Complete a private row for every internal storage device before placing models, containers,
workspaces, or large caches on it.

| Field            | Record privately for each device                        |
| ---------------- | ------------------------------------------------------- |
| Role             | System/home, data/workspace, removable, or unused       |
| Encryption       | Encryption state and recovery process                   |
| Mount point      | Chosen path and mount ownership                         |
| Capacity         | Total, free capacity, and expected growth               |
| Data classes     | Models, containers, worktrees, caches, backups, or none |
| Backup inclusion | Included, excluded, and reason                          |
| Recovery         | How the data is restored after loss or replacement      |

Do not assume a particular drive count, filesystem, mount point, or capacity. A second internal
drive can improve capacity or local recovery options, but it is not an independent backup.

After normal Ryoku provisioning, capture the read-only result of:

```sh
./setup.sh --divine --format json
```

Use its root and home free-space values with the decision record. Re-check capacity before a large
model download, container image pull, or workspace migration.

## 3. Where things rest

Hallow claims only its own ground in your home:

- Receipts: `~/.local/state/hallow/receipts/`
- Explicit replacement backups: `~/.local/state/hallow/backups/`
- Portable application payloads: `~/.local/share/hallow/apps/`

Choose the location for every other large data class per machine:

- **Worktrees and reproducible build caches:** use the data location selected in the private record.
- **Container images and volumes:** inspect the selected Podman storage driver before reserving
  space or configuring bind mounts. This repository does not assume a runtime storage path.
- **Local models:** choose a data location only when the machine uses a supported local-model path.
  Record the capacity requirement and revisit it during the target-specific model validation.

Do not make a path a repository default merely because it suits one machine.

## 4. Backup and restore: the reliquary

Hallow neither installs nor configures backup software. Choose it separately; Hallow
does not configure credentials, write retention policy, enable timers, or run backups. Ryoku's own
snapper/snap-pac snapshots around pacman transactions are a rollback convenience, not a backup:
they live on the same disk and do not protect against drive failure.

Before relying on a machine:

1. Choose an encrypted external or remote backup destination outside the machine's internal storage.
2. Record privately which data is included, which reproducible caches are excluded, the retention
   policy, and where passphrases and recovery material are stored.
3. Perform and record a restore drill for one representative configuration file and one workspace
   file. A completed backup job without a restore drill is not sufficient evidence.

Keep backup destination details, credentials, passphrases, and restore evidence out of this repository.

## 5. Ryoku and developer prerequisites

Complete Ryoku's normal installation first. `pacman`, `yay`, and `flatpak` ship with every Ryoku
CachyOS install; Hallow does not bootstrap them. Ryoku's own
[preinstalled inventory](https://github.com/Ryoku-dev/ryoku/blob/main/docs/preinstalled.md)
already covers a broad base, developer-toolchain, and CLI/TUI set; the grimoire adds only what is
not already there, plus the pinned/versioned entries Hallow wants exact control over
(archive-method apps, uv/npm tools). Unlike Aurora's `ujust bbrew`/`ujust cncf` convenience
bundles, Ryoku has no equivalent single-command extra-bundle installer: anything beyond the
grimoire and Ryoku's own defaults is a manual `pacman`/`yay`/RyoStore decision, not something
`./setup.sh` runs or checks for you.

Podman is installed through the grimoire and its circles (a plain `pacman` package, no manual group
or service setup, unlike Docker Engine). If a selected tool needs Podman's Docker-API-compatible
socket (Lazydocker), enable it yourself:

```sh
systemctl --user enable --now podman.socket
export DOCKER_HOST="unix:///run/user/$(id -u)/podman/podman.sock"
```

This is an unprivileged per-user systemd unit, not a root-equivalent group grant; `./setup.sh`
still never runs `systemctl enable` for you, consistent with every other application.

Drawing the sigils installs `.zshrc` and `~/.config/hallow/setup.zsh`, but Hallow never
runs `chsh` or otherwise changes your login shell. Ryoku is a normal mutable Arch/CachyOS system,
so `chsh` is fully available (unlike Aurora's Fedora Kinoite-family atomic desktop, which
deliberately did not ship `util-linux-user` and warned against changing the login shell on
atomic-desktop images at all). Changing the login shell here carries none of that specific risk,
but Hallow still does not do it for you, since it is a machine-wide, login-affecting change
that deserves an explicit decision:

```sh
sudo usermod --shell "$(command -v zsh)" "$USER"
```

Confirm the path is listed in `/etc/shells` first (Arch's `zsh`/`fish` packages register
themselves there automatically), or `pkexec` and other PAM-aware tools will error afterward. Log
out and back in before the change takes effect. If you would rather not touch the account's login
shell, activate Zsh per terminal profile instead (for example, Kitty's `shell` setting, or your
terminal's equivalent profile command field); new windows then start Zsh interactively, which
sources `.zshrc` and activates the deployed prompt, aliases, and Zoxide/fzf hooks exactly as if it
were the login shell.

After prerequisites are present, use this sequence:

```sh
# Divine readiness. Nothing is installed or written.
./setup.sh --divine --format json

# Scry a narrow summoning. Nothing is installed or written.
./setup.sh --apps-only --summon helix,bat,eza,git,starship

# Inscribe a reviewed plan before an explicit binding.
./setup.sh --apps-only --summon omp --invite omp --format json --inscribe omp-plan.json
```

Bind (`--bind` / `--apply`) only after reading the selection and the scrying. Invitations, old
wards, and explicit replacement rules remain in force. Binding itself will prompt for your password
once per `sudo pacman`/`yay`-sourced catalog entry it installs; review the printed command before
approving each prompt.

The `base` circle selects Helix as the primary terminal editor; Micro remains
selectable separately. Arch's package exposes `/usr/bin/helix`, so setup adds a
conflict-preserving `~/.local/bin/hx` wrapper for `hx` when Helix is selected.
Hallow's Zsh sets `EDITOR`/`VISUAL` to `hx` only if Helix and the wrapper are available
and you have not already set those variables. It loads the Dracula-Sakura
Starship config from `~/.config/hallow/starship.toml` when `STARSHIP_CONFIG`
is unset and runs Fastfetch with `~/.config/hallow/fastfetch/config.jsonc`
in new interactive terminals (not in `AI_AGENT` sessions). These private
configs survive Ryoku doctor's overlay-fork cleanup without changing Ryoku's
active Starship/Fastfetch files. Language servers and clipboard tools are
optional integrations. Preview any additional selection before approving an apply:

```sh
./setup.sh --apps-only --summon pass,calibre,flameshot,libreoffice,prettier --invite prettier
./setup.sh --apps-only --summon eilmeldung --invite eilmeldung
```

`pass` installs only its CLI; manually create or choose a GPG key and initialize your
password store before use. The optional `hf` CLI comes from `python-huggingface-hub`;
llama.cpp can use `-hf` without it, and setup does not download models. Prettier is pinned
to `3.9.10` and installed via pacman `pnpm` into user-owned
`~/.local/share/hallow/pnpm/`; its `bin/prettier` is on the managed Zsh PATH. Even summoning Prettier alone
plans the pacman pnpm prerequisite if missing. This workstation CLI is distinct
from the repository's `npm ci` developer dependency.

After installing Eilmeldung, configure feeds yourself on first run; Hallow does not
import feeds or touch an existing RSS database. Start Calibre and choose an ebook library
manually; no books are imported by setup. Check launch/runtime compatibility for these
apps on the target, not during a preview. Existing installed apps and personal
data are never uninstalled automatically. If you previously installed the Flatpak editions
of Flameshot or LibreOffice, review them manually; LibreOffice now comes from pacman
`libreoffice-fresh`, and any old user-owned `~/.local/bin/soffice` or
`~/.local/bin/libreoffice` Flatpak wrappers may shadow pacman's commands. Review and remove
only unwanted wrappers yourself, without touching documents.

## 6. Many machines, one coven: dotfile sync (chezmoi)

Hallow draws the Dracula-Sakura sigils and summons grimoire applications; it does not sync general
personal configuration across your workstations. If you keep several machines aligned, do that
with `chezmoi` as a separate, manual step run **after** `./setup.sh --bind` on each machine.
`chezmoi` is a plain grimoire entry (`pacman`, in no circle), so summon it explicitly:

```sh
./setup.sh --apps-only --summon chezmoi --bind
chezmoi init --apply <your-dotfiles-remote>
```

Keep ownership of every path non-overlapping, so the two tools never fight over the same file:

- This repository owns everything under `dotfiles/`: `.zshrc`, `~/.config/hallow/setup.zsh`,
  the Ryoku-owned overlay files under `~/.config/ryoku/user_edits/` (Kitty, Fastfetch, Yazi,
  Starship), and the remaining Dracula-Sakura app configs (Bat, Micro, btop, Lazydocker, Lazygit,
  Trippy, and the OMP theme file). They are generated from `theme/palette.json` and
  reproduced
  identically by `./setup.sh --theme-only --bind` on every workstation; that command already is
  your cross-machine sync for appearance. Do not also put these paths under chezmoi: `chezmoi
apply` overwrites to match its source, and Hallow's conflict-preserving deploy would then
  treat the chezmoi-written file as an old ward it must preserve on every later run. Also
  keep chezmoi out of `~/.config/ryoku/` entirely: `ryoku materialize`/`ryoku update` already own
  parts of that tree outside the `user_edits` overlay.
- `dotfiles/.zshrc` sources `~/.zshrc.local` when present, and Hallow never creates or
  writes that file. Point chezmoi at `~/.zshrc.local` and any other personal configuration this
  repository does not manage: git identity, SSH config, personal shell functions/aliases,
  secrets, and anything outside `dotfiles/`.

On a new machine, run `./setup.sh --bind` (and `--theme-only --bind` if drawing the sigils
separately) first, then `chezmoi init --apply`; chezmoi layers your synced personal
configuration on top without touching anything this repository manages.

## 7. Rites for specific machines

Keep machine-specific validation separate from this machine-neutral consecration:

- Ryoku install, desktop, Podman, and Vulkan acceptance: issue #25.
- AMD Radeon local-model validation and model capacity evidence: issue #18.
- Additional storage and GPU presentation in Fastfetch or btop: issue #24.

Each target should supply only sanitized facts to those follow-ons: Ryoku version, architecture,
selected catalog IDs, free-space evidence, and the private decision record's conclusions. Do not
commit private machine identifiers or secrets.
