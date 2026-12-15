# ADR-0008: Every host runs a default-deny firewall and a fixed hardening set, and the skip list is deliberate

**Status:** Accepted
**Date:** 2026-12-15, in UTC
**Refs:** [#278](https://github.com/vixygrey/hallow/issues/278); [#281](https://github.com/vixygrey/hallow/issues/281)

## Context

Before this record, Hallow set no firewall, no `security.*` option, no systemd hardening, and no sysctl override; a grep over `modules/` and `hosts/` found none.
The investigation in #278 found the parts other layers already own: Ryoku's NixOS module sets `security.polkit` with its own rules, ships its own PAM services for qylock, and writes the logind lid configuration; the nixos-hardware Framework modules set nothing in this area.
NixOS 26.11 already defaults `boot.kernel.sysctl` to `kernel.kptr_restrict = 1` and sets inotify and `vm.max_map_count` limits.

The hosts are daily-driver desktops and laptops, not servers.
The gaming host runs the CachyOS kernel with games.
The dev machines run Docker (through Ryoku's optional apps) and rootless Podman plus ungoogled-chromium, all of which depend on container bridges, user namespaces, and the Chromium sandbox.

## Decision

All of the following lives in `modules/common.nix`, so every host gets it:

- `networking.nftables.enable = true` and `networking.firewall.enable = true`: a default-deny inbound firewall on the nftables backend.
  Loopback, established and related traffic, and DHCP clients are allowed by the firewall module itself.
  ICMP echo is not allowed.
- `networking.firewall.trustedInterfaces = [ "docker0" "podman0" "cni-podman0" ]`, so Docker and rootless Podman keep forwarding with the firewall on.
- `boot.kernel.sysctl`: `kernel.dmesg_restrict = 1`, `kernel.yama.ptrace_scope = 2`, `kernel.unprivileged_bpf_disabled = 1`, `net.core.bpf_jit_harden = 2`, `kernel.kexec_load_disabled = 1`.
- `boot.kernelParams`: `slab_nomerge`, `init_on_alloc=1`, `init_on_free=1`, `page_alloc.shuffle=1`, `vsyscall=none`.
- `services.journald.settings.Journal`: `SystemMaxUse = "1G"`, `SystemMaxFileSize = "100M"`, `MaxFileSec = "1month"`, `RateLimitIntervalSec = "30s"`, `RateLimitBurst = 1000`.
- `systemd.coredump.settings.Coredump`: `Storage = "external"`, `ProcessSizeMax = "2G"`.

Deliberately not set, on purpose:

- No `security.apparmor.enable`, `security.lockKernelModules`, `security.protectKernelImage`, `security.forcePageTableIsolation`, `security.allowSimultaneousMultithreading`, or auditd: they risk breaking GPU module loading, games, or suspend on daily-driver machines, or cost more than they return.
- `security.allowUserNamespaces` stays true: rootless Podman and the Chromium sandbox need it.
- No logind `IdleAction`: `ryoku-idle` owns idle, lock, screen-off and suspend, and a systemd-level action would race it.
- No KDE Connect ports (UDP/TCP 1714-1764): the Phone feature is not used.
- No hibernate anywhere: `services.upower.criticalPowerAction` is pinned to `PowerOff` (#281).
- `kernel.perf_event_paranoid` is not set.

## Consequences

- Inbound traffic is dropped by default on every host.
  Outbound is unrestricted, so this is not egress filtering.
- Anything reachable from the LAN must be named deliberately, in `allowedTCPPorts` or `allowedUDPPorts`.
  Container ports published on 127.0.0.1 keep working because loopback is trusted.
- The container bridges are trusted, so traffic from containers is accepted.
  That is the price of Docker and Podman working.
- To verify on a machine: `sudo nft list ruleset`, `sysctl kernel.dmesg_restrict kernel.yama.ptrace_scope kernel.unprivileged_bpf_disabled net.core.bpf_jit_harden kernel.kexec_load_disabled`, `journalctl --disk-usage`, `coredumpctl list`.
- `init_on_alloc`, `init_on_free` and `slab_nomerge` add a small allocation and memory cost; not benchmarked on these hosts.
- The changes reach a machine with `nh os switch`, like everything else.

## Alternatives considered

- iptables backend instead of nftables: nftables is the maintained backend on 26.11 and the direction upstream is going.
- firewalld: another daemon and ruleset to learn; the NixOS firewall module covers the need.
- KDE Connect LAN ports: dropped, the Phone feature is unused.
- `kernel.perf_event_paranoid = 3`: skipped; some profiling tools want unprivileged perf.
- `security.apparmor.enable`: rejected for a desktop daily driver; profiles can break apps in ways that are hard to debug.
- `security.lockKernelModules` and `security.protectKernelImage`: rejected; risk to GPU drivers, games and suspend.
- auditd: rejected; audit overhead and log volume on a desktop outweigh the benefit.
- logind `IdleAction`: rejected; it would race `ryoku-idle`.
- `security.allowUserNamespaces = false`: rejected; it breaks rootless Podman and the Chromium sandbox.
