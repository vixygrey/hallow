---
status: built
decisions: [host-hardening]
specs: []
---

# Host hardening

The [host-hardening](../decisions/host-hardening.md) decision.

Every host gets the same settings, from files `./install` places (below):

- A default-deny inbound firewall on nftables, with the container bridges trusted, so Docker and rootless Podman keep forwarding.
- sysctl: `kernel.dmesg_restrict = 1`, `kernel.yama.ptrace_scope = 2`, `kernel.unprivileged_bpf_disabled = 1`, `net.core.bpf_jit_harden = 2`, `kernel.kexec_load_disabled = 1`, and `dev.tty.legacy_tiocsti = 0`.
- Kernel parameters: `slab_nomerge`, `init_on_alloc=1`, `init_on_free=1`, `page_alloc.shuffle=1`, `vsyscall=none`.
- The journal: `SystemMaxUse=1G`, `SystemMaxFileSize=100M`, `MaxFileSec=1month`, `RateLimitIntervalSec=30s`, `RateLimitBurst=1000`.
- Core dumps: `Storage=external`, `ProcessSizeMax=2G`.

## The files

`./install` places these settings as files from `system/base/`, which mirrors the root of the file system, and lists each in `/var/lib/hallow/manifest`.
A circle's own system files are in `system/<circle>/`, placed only on the hosts that turn it on; a file keeps its executable bit, and is owned by root.

- `/etc/hallow/firewall.nft`, loaded by `/etc/systemd/system/hallow-firewall.service`: `table inet hallow`, the default-deny inbound firewall, plus TCP and UDP port 53317 for LocalSend.
  It never flushes the ruleset, so the container runtimes' tables work beside it.
  CachyOS's installer turns on `ufw`, which owns the whole ruleset, so `./install` disables it and removes `ufw` and `ufw-extras`, after Hallow's firewall is in place.
- `/etc/sysctl.d/99-hallow.conf`: the sysctl settings above; `dev.tty.legacy_tiocsti = 0` is for the [sandbox](sandbox.md#sandbox).
- A `KERNEL_CMDLINE[default]+=` line of `/etc/default/limine` with the kernel parameters above, after the comment line `# hallow: ./install manages the next line`; `./install` runs `limine-mkinitcpio` when it changes.
  The mark has a line of its own because `limine-entry-tool` reads no comment at the end of a line, and copies one onto the kernel command line, where the initramfs stops reading at its `#`, before `root=` (#357).
- `/etc/systemd/journald.conf.d/99-hallow.conf` and `/etc/systemd/coredump.conf.d/99-hallow.conf`: the journal and coredump limits above.
- To verify on a machine: `sudo nft list table inet hallow`, `systemctl status hallow-firewall.service`, `grep hallow /etc/default/limine`, `cat /proc/cmdline`, and the sysctl, `journalctl --disk-usage` and `coredumpctl list` checks below.
- `./scripts/check-system` (CI's system job) parses the firewall with `nft`, verifies the unit, and checks every sysctl key exists in the kernel; `./scripts/check-install` checks what the installer writes and reloads.
- The firewall's input chain accepts loopback, established and related traffic, ICMPv6 except redirects, node information queries and ping, DHCPv6 replies, and the container bridges `docker0`, `podman0` and `cni-podman0`.
  LocalSend asks before accepting each transfer.
  Stopping the unit removes only Hallow's table; Arch's `nftables.service`, which flushes every table when it stops, stays off.
- CachyOS-Settings' `kernel.kptr_restrict = 2` and `kernel.unprivileged_userns_clone = 1` stay; the sandbox and rootless Podman need user namespaces.
- `/etc/default/limine` is the only file `limine-entry-tool` reads the kernel line from. CachyOS's installer writes its own line there, which `./install` leaves as it is, and `./install` rebuilds the boot entries with `limine-mkinitcpio`. `./install` refuses a machine without the file, naming the installer's Limine choice.
- The journal file sorts after CachyOS's `00-journal-size.conf`, so it replaces CachyOS's 50M; CachyOS's three-day coredump cleanup stays.
- `./install` removes a file listed in the manifest that Hallow no longer ships, and runs only the reload a changed file needs.
- Deliberately not set: AppArmor, locked kernel modules, a protected kernel image, auditd, KDE Connect's ports, and outbound filtering ([host-hardening](../decisions/host-hardening.md)).

## ClamAV

The weekly scan the README describes comes with the `security` circle, so with the dev hosts, from the files in `system/security/`.

- Arch's `clamav` package brings the daemon and its signature updates: `./install` enables `clamav-daemon.socket` and `clamav-freshclam.service`, which checks for new signatures every two hours, Arch's default.
- The scan is `hallow-clamdscan@<you>.service`, run by its timer at noon on Sundays, or at the next start if the machine was off; the folder list is in `/usr/local/lib/hallow/clamdscan`.
  A folder that doesn't exist is skipped.
- The daemon's socket waits for the first signatures, so on a new machine the first scan comes after freshclam has fetched them.
- Read the last scan with `journalctl -u 'hallow-clamdscan@*' -n 50`.

## Containers and Trippy

- **Docker**, with the `developer` circle: `docker`, `docker-buildx` and `docker-compose`, started by `docker.socket` when something first uses it, never at boot. You aren't in the `docker` group, so `docker` needs sudo.
- **Podman**, with the `other` circle: rootless `podman` and `podman-compose`, with `aardvark-dns` for names between containers. `/etc/containers/networks/podman.json` is the default network with DNS on; rootless Podman keeps its own default network, which whether names resolve on is checked on `dev-laptop`.
- **Trippy**: `./install`, and `/etc/pacman.d/hooks/hallow-trippy.hook` after each upgrade, give `/usr/bin/trip` the raw-socket capability (`cap_net_raw`), so it never runs as root. That lets anyone on the machine trace.

## Local models

The `ai` circle's models come from the files in `system/ai/`:

- `/usr/local/bin/hallow-fetch-models` fetches each model into `~/models`, pinned to a revision of its Hugging Face repository; `llama-models.service` runs it at login, and `llama-server.service` serves the models on `127.0.0.1:8080`. Both are user units in `/etc/systemd/user/`, enabled for you.
- `~/.config/llama.cpp/models.ini` is the presets with your home's path filled in; llama-server restarts when they change.
- `/etc/systemd/system/user@.service.d/hallow-memlock.conf` lets your user manager give llama-server unlimited locked memory, from your next login.
- A host's `HALLOW_GTT_GIB` (48 on both dev hosts) puts `ttm.pages_limit` and `ttm.page_pool_size` on Hallow's kernel line: how much RAM the GPU may map, a ceiling rather than a reservation.

## Deliberately not set

- No AppArmor, locked kernel modules, protected kernel image, forced page table isolation, disabled simultaneous multithreading, or auditd: they risk breaking GPU module loading, games, or suspend on daily-driver machines, or cost more than they return.
- User namespaces stay allowed: rootless Podman, the sandbox and the Chromium sandbox need them.
- No logind `IdleAction`: Noctalia's `[idle]` settings own idle locking and screen-off, and a systemd-level action would race them.
- No KDE Connect ports (UDP/TCP 1714-1764): the Phone feature is not used.
- `kernel.perf_event_paranoid` is not set.

## Outbound traffic

- **Hallow doesn't enable OpenSnitch** on any host, and outbound traffic stays open, as the host-hardening decision says.
- **Credentials are kept from untrusted code by the sandbox** (the sandbox decision), and from plain files by the README's Keeping secrets section, not by blocking where code connects.

## What it costs

- Inbound traffic is dropped by default on every host.
- Anything reachable from the LAN must be named deliberately, in `firewall.nft`.
- The container bridges are trusted, so traffic from containers is accepted.
- To verify on a machine: `sudo nft list ruleset`, `sudo sysctl kernel.dmesg_restrict kernel.yama.ptrace_scope kernel.unprivileged_bpf_disabled net.core.bpf_jit_harden kernel.kexec_load_disabled`, `journalctl --disk-usage`, `coredumpctl list`.
- `init_on_alloc`, `init_on_free` and `slab_nomerge` add a small allocation and memory cost; not benchmarked on these hosts.
- The changes reach a machine with `./install`, like everything else.
