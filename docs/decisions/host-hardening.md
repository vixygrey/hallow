---
status: accepted
date: 2026-12-15
area: hosts
scope: repo
---

# Host hardening

Every host runs a default-deny inbound nftables firewall and a fixed kernel, sysctl, journald, and coredump hardening set, with a deliberate skip list and outbound traffic left open, over AppArmor, OpenSnitch, or locked kernel modules.
Daily-driver desktops get the protections that don't break GPUs, games, containers, or suspend.
The cost is no egress filtering, and trusted container bridges.

## Decision

[design.md](../design.md#host-hardening) lists every setting, what is deliberately not set, and how to verify it on a machine.
Credentials are kept from untrusted code by the [sandbox](sandbox.md), not by blocking where code connects.

## Options considered

- **A fixed set in `modules/common.nix` (chosen):** every host gets it, and each skip is written down.
- **AppArmor, locked kernel modules, auditd:** risks to GPU drivers, games, and suspend, or more cost than return.
- **OpenSnitch:** prompts and rules for every outbound connection, where the sandbox already keeps credentials away.

## Consequences

Anything reachable from the LAN must be named in `allowedTCPPorts` or `allowedUDPPorts`.

## History

- 2026-12-15: decided as ADR-0008; [its last text](https://github.com/vixygrey/hallow/blob/19a098a90da6614dac76b2b60c8a5886fb422e0a/docs/decisions/0008-host-hardening.md).
- 2026-12-15: decided as ADR-0011 (no OpenSnitch); [its last text](https://github.com/vixygrey/hallow/blob/19a098a90da6614dac76b2b60c8a5886fb422e0a/docs/decisions/0011-no-opensnitch.md).
- 2026-12-19: moved from ADR-0008 and ADR-0011 to this topic file, with its detail in [design.md](../design.md).
