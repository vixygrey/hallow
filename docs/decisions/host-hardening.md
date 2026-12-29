---
status: accepted
area: hosts
scope: repo
---

# Host hardening

Every host runs a default-deny inbound nftables firewall in Hallow's own table and a fixed kernel, sysctl, journald and coredump hardening set, over AppArmor, OpenSnitch, or a firewall owning the whole ruleset.
Desktops keep what GPUs, games, containers and suspend need; CachyOS's ufw goes.
The cost is no egress filtering, trusted container bridges, and LocalSend's port open to the LAN.

## Decision

The settings are the same on every host, in files `./install` places.
[design/host-hardening.md](../design/host-hardening.md#host-hardening) lists each, with its check.

- `table inet hallow` drops inbound traffic by default and accepts LocalSend's port 53317; it never flushes the ruleset, so other tables work beside it.
- `./install` records each file it places in `/var/lib/hallow/manifest`.
- AppArmor, locked modules, auditd and outbound filtering stay off; the [sandbox](sandbox.md) keeps credentials from untrusted builds and OMP, and each other coding agent's own sandbox from that agent.

## Options considered

- **A fixed set, in Hallow's own firewall table (chosen):** every host gets it, and each skip is written down.
- **ufw, or `nftables.service`:** each owns the whole ruleset, blocking LocalSend.
- **AppArmor, locked modules, auditd, or OpenSnitch:** risks to GPU drivers, games and suspend, more cost than return, or a prompt per outbound connection.

## Consequences

- A port the LAN needs is opened in `system/base/etc/hallow/firewall.nft`.
- Anything on the LAN can reach LocalSend, which declines a transfer nobody accepts within a minute.

## History

- 2026-12-15: first recorded, from [ADR-0008](https://github.com/vixygrey/hallow/blob/19a098a90da6614dac76b2b60c8a5886fb422e0a/docs/decisions/0008-host-hardening.md) (#278).
- 2026-12-15: decided as ADR-0011 (no OpenSnitch); [its last text](https://github.com/vixygrey/hallow/blob/19a098a90da6614dac76b2b60c8a5886fb422e0a/docs/decisions/0011-no-opensnitch.md).
- 2026-12-19: moved from ADR-0008 and ADR-0011 to this topic file, with its detail in [design.md](../design/README.md).
- 2026-12-20: rewritten in #347 for CachyOS and Ryoku: Hallow's own firewall table, the files the installer places, and LocalSend's port; [the last text](https://github.com/vixygrey/hallow/blob/80fe14c6135f6a9ef5ca665e030606ab97d5611a/docs/decisions/host-hardening.md).
- 2026-12-21: trimmed to Muniment's limits with the same decision, the detail moved to [design.md](../design/host-hardening.md#host-hardening), and OpenSnitch joined to the other skipped protections (#359); [the last text](https://github.com/vixygrey/hallow/blob/bd78fe134bd8e7ab79654b96c29aa088e9825ffd/docs/decisions/host-hardening.md).
- 2026-12-27: the NixOS half goes, because no machine runs NixOS and the flake is gone (#374); [the old text](https://github.com/vixygrey/hallow/blob/c17fb34d037d3f3b4bfbd61a25fba2083bf6c482/docs/decisions/host-hardening.md).
- 2026-12-28: Ryoku goes for CachyOS's Hyprland and Noctalia edition, whose ufw `./install` removes (#375); [the old text](https://github.com/vixygrey/hallow/blob/fb36dcebc9b616d78ad5f67b8bcb8919c16261c2/docs/decisions/host-hardening.md).
- 2026-12-29: the sandbox rule names each coding agent's own sandbox beside Hallow's (#376); [the old text](https://github.com/vixygrey/hallow/blob/db7114f82cb5e4a4382125976d855f2e0e66e131/docs/decisions/host-hardening.md).
