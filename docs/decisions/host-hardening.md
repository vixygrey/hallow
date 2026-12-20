---
status: accepted
date: 2026-12-20
area: hosts
scope: repo
---

# Host hardening

Every host runs a default-deny inbound nftables firewall in a table of Hallow's own, and a fixed kernel, sysctl, journald and coredump hardening set, with a deliberate skip list and outbound traffic left open, over AppArmor, OpenSnitch, locked kernel modules, or a firewall that owns the whole ruleset.
Daily-driver desktops get the protections that don't break GPUs, games, containers, suspend, or Ryoku's own features.
The cost is no egress filtering, trusted container bridges, and LocalSend's port open to the LAN.

## Decision

The settings are the same on every host; on NixOS they live in `modules/common.nix`, and on CachyOS `./install` places them as the files below.
[design.md](../design.md#host-hardening) lists them with how to verify each on a machine.

- **Firewall:** `table inet hallow`, loaded by `hallow-firewall.service` from `/etc/hallow/firewall.nft`.
  - Its input chain drops by default, and accepts loopback, established and related traffic, ICMPv6 except redirects, node information queries and ping, DHCPv6 replies, and the container bridges `docker0`, `podman0` and `cni-podman0`.
  - It accepts TCP and UDP port 53317, so LocalSend can receive; Ryoku's receiver asks before accepting each transfer.
  - It never flushes the ruleset or touches another table, so Ryoku's `ryoku_kill_switch` table and the container runtimes' tables work beside it, and stopping the unit removes only Hallow's table.
    Arch's `nftables.service`, which flushes every table when it stops, stays off.
- **sysctl**, in `/etc/sysctl.d/99-hallow.conf`: `kernel.dmesg_restrict = 1`, `kernel.yama.ptrace_scope = 2`, `kernel.unprivileged_bpf_disabled = 1`, `net.core.bpf_jit_harden = 2`, `kernel.kexec_load_disabled = 1` and `dev.tty.legacy_tiocsti = 0`.
  CachyOS-Settings' `kernel.kptr_restrict = 2` and `kernel.unprivileged_userns_clone = 1` stay; the sandbox and rootless Podman need user namespaces.
- **Kernel command line:** `slab_nomerge init_on_alloc=1 init_on_free=1 page_alloc.shuffle=1 vsyscall=none`, on one marked `KERNEL_CMDLINE[default]+=` line of `/etc/default/limine`, the only file `limine-entry-tool` reads it from.
  Ryoku rewrites only its own `quiet splash` line there; when Hallow's line changes, `./install` rebuilds the boot entries with `limine-mkinitcpio`, as Ryoku does.
- **Journal**, in `/etc/systemd/journald.conf.d/99-hallow.conf`: at most 1G, in files of at most 100M kept at most a month, rate-limited to 1000 messages in 30 seconds.
  It sorts after CachyOS's `00-journal-size.conf`, so it replaces CachyOS's 50M.
- **Coredumps**, in `/etc/systemd/coredump.conf.d/99-hallow.conf`: stored as files, at most 2G each; CachyOS's three-day cleanup stays.
- **Placing the files:** `./install` writes a file only when its content differs, lists every file it placed in `/var/lib/hallow/manifest`, removes a listed file Hallow no longer ships, and runs only the reload a changed file needs.
- **Deliberately not set:** AppArmor, locked kernel modules, a protected kernel image, auditd, KDE Connect's ports, and outbound filtering.
  Credentials are kept from untrusted code by the [sandbox](sandbox.md), not by blocking where code connects.

## Options considered

- **A fixed set, with Hallow's own firewall table (chosen):** every host gets it, each skip is written down, and it leaves CachyOS's and Ryoku's own settings and tables alone.
- **ufw, or `nftables.service` with `/etc/nftables.conf`:** each owns the whole ruleset, and would block LocalSend or remove Ryoku's kill switch table.
- **AppArmor, locked kernel modules, auditd:** risks to GPU drivers, games, and suspend, or more cost than return.
- **OpenSnitch:** prompts and rules for every outbound connection, where the sandbox already keeps credentials away.

## Consequences

- Anything reachable from the LAN must be accepted in `system/base/etc/hallow/firewall.nft` (on NixOS, in `allowedTCPPorts` or `allowedUDPPorts`).
- Anything on the LAN can reach LocalSend's listener, which declines a transfer nobody accepts within a minute.
- That Hallow's kernel line survives `ryoku update` and `ryoku doctor` is read from Ryoku's source and checked on `dev-laptop`, not yet on a machine.

## History

- 2026-12-15: decided as ADR-0008; [its last text](https://github.com/vixygrey/hallow/blob/19a098a90da6614dac76b2b60c8a5886fb422e0a/docs/decisions/0008-host-hardening.md).
- 2026-12-15: decided as ADR-0011 (no OpenSnitch); [its last text](https://github.com/vixygrey/hallow/blob/19a098a90da6614dac76b2b60c8a5886fb422e0a/docs/decisions/0011-no-opensnitch.md).
- 2026-12-19: moved from ADR-0008 and ADR-0011 to this topic file, with its detail in [design.md](../design.md).
- 2026-12-20: rewritten in #347 for CachyOS and Ryoku: Hallow's own firewall table, the files the installer places, and LocalSend's port; [the last text](https://github.com/vixygrey/hallow/blob/80fe14c6135f6a9ef5ca665e030606ab97d5611a/docs/decisions/host-hardening.md).
