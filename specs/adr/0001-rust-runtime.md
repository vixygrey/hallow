# ADR 0001: Rewrite Hallow's runtime in Rust

- Status: accepted
- Date: 2026-12-11
- Spec: [Rust port and guided-rite TUI](../rust-port.md)

## Context

Hallow's runtime is about 2,300 lines of Python 3.11 that use only the standard library. A test suite of about 2,200 lines protects it. Python was chosen because Ryoku ships it, so a fresh machine can run `./setup.sh` with nothing installed first.

The maintainer works mainly in Rust. Hallow's logic (conflict preservation, symlink-safe writes, checksum-verified archives, receipts, and plan digests) benefits from strong types. The guided rite would also benefit from a real terminal interface, which Rust's ratatui ecosystem makes practical.

## Decision

Replace the Python runtime with a single Rust binary, in phases, behind a differential harness that proves byte-for-byte parity before cutover. Then add a ratatui guided rite on top of the same planner.

- `setup.sh` builds the binary with `cargo build --release --locked` and execs it. If `cargo` is missing, it stops and prints the pacman command. It never installs a toolchain itself.
- Catalog, circles, palette, and dotfiles are embedded at build time.
- The "standard library only" rule becomes "few, well-known crates, pinned in `Cargo.lock`, checked by `cargo deny`".
- Plan schema moves to version 5. Receipts, launchers, spec digests, and the catalog digest stay byte-compatible.

## Consequences

- Ryoku ships `rust` in its base package set, so a fresh machine needs nothing extra. If the toolchain was removed, `setup.sh` prints the pacman command to restore it.
- The first run builds for a minute or two. Later runs rebuild only when code or data changed.
- Third-party crates become part of Hallow's supply chain, controlled by `Cargo.lock`, `--locked`, `cargo deny`, and Dependabot.
- Machines set up by the Python version keep working with no reinstall and no rewritten files. Plans inscribed by the Python version must be inscribed again.
- When the port is done, the repository has no Python, neither at runtime nor in development tooling.
- The guided rite gains a full-screen TUI. The line-based prompts remain as the `--plain` accessible fallback.

## Alternatives considered

- **Stay with Python.** Lowest effort and no bootstrap cost, but no single binary, weaker typing, and a harder path to a rich TUI.
- **Go.** One static binary with a strong standard library (JSON, hashing, archives), so it stays closest to the "standard library only" rule. Rejected because the maintainer's other tools (Ruskey, Compass, TrueNorth) are Rust, and ratatui suits the TUI goal.
- **Bash.** Nothing to install, but too fragile for the safety logic and too hard to test thoroughly.
