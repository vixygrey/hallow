# ADR-0011: Hallow doesn't run OpenSnitch; outbound traffic stays open, and the sandbox keeps credentials from untrusted code

**Status:** Accepted
**Date:** 2026-12-15, in UTC
**Refs:** [#286](https://github.com/vixygrey/hallow/issues/286) (item 4); [ADR-0008](0008-host-hardening.md), [ADR-0010](0010-sandbox.md)

## Context

[ADR-0008](0008-host-hardening.md) denies inbound traffic and leaves outbound unrestricted: it is not egress filtering.
#286 asks whether to add OpenSnitch, a per-application outbound firewall that asks you the first time each program connects somewhere, or to record why not.

OpenSnitch's rules identify a program by its executable's path, or by a checksum of it; nixos-26.11's own example rule matches `process.path`.
On NixOS, every program's path is under `/nix/store/<hash>-<name>-<version>/`, and the hash changes whenever the package or anything it's built from changes, which is most `nh os switch` runs.
A rule written for one path stops matching after an update, and OpenSnitch asks again; a rule written as a regular expression over the path survives updates, but has to be written by hand for each program, and a loose one matches more programs than intended.

The threat #286 is about is untrusted code running as you, an agent or a poisoned dependency, reading your credentials and sending them out.
[ADR-0010](0010-sandbox.md) handles that at the other end: sandboxed code finds no keys, tokens or browser data to send.

## Decision

- **Hallow doesn't enable OpenSnitch** on any host, and outbound traffic stays open, as ADR-0008 says.
- **Credentials are kept from untrusted code by the sandbox** (ADR-0010), and from plain files by the README's Keeping secrets section, not by blocking where code connects.

## Consequences

- No prompts after each update, and no rules to rewrite.
- Code that runs outside the sandbox, as you, can still send anything you can read anywhere; nothing on the network side stops it. The sandbox only protects what runs in it, so running untrusted code there stays your habit to keep.
- Code inside the sandbox can still send the project it was given, since the network is shared; that is ADR-0010's cost, unchanged.
- A program that phones home unexpectedly goes unnoticed: nothing lists outbound connections per program.
- Revisit if OpenSnitch, or another outbound firewall, can match programs by Nix package name rather than store path, or if Hallow gains a reason to watch outbound traffic other than credential theft.

## Alternatives considered

- **Adopt OpenSnitch on the dev machines, in prompt mode:** sees and can stop every new outbound connection, but asks again for most programs after most updates, and rules break silently when a path changes. Prompt fatigue makes the answers habitual, which defeats the prompts.
- **OpenSnitch with hand-written regular-expression rules declared in Nix:** survives updates, but each program needs its own rule, kept by hand, and a missing rule means either a prompt or a silent allow, depending on the default action.
- **Outbound rules in nftables, by destination:** no prompts, but nftables can't tell programs apart, so it either blocks everything or lets everything a browser or package manager needs through.
