# ADR 0002: Support only gzip-compressed archives in the Rust port

- Status: accepted
- Date: 2026-12-11
- Spec: [Rust port and guided-rite TUI](../rust-port.md#crates)
- Issue: #126

## Context

The Python version opens tar archives with `tarfile.open(path, "r:*")`, which accepts uncompressed tar, gzip, bzip2, and xz, plus zstd on Python 3.14 (the version Ryoku ships). For `.deb` packages it uses a data member named `data.tar`, `data.tar.gz`, `data.tar.xz`, or `data.tar.bz2`.

Matching all of that in Rust would add `liblzma` (a C library) and `bzip2` to Hallow's supply chain, for formats no catalog entry uses. Checked on 2026-12-11, every archive artifact in the catalog is one of these:

- `raw`: a single uncompressed file (omp, hadolint, the wallpaper).
- A `.tar.gz` whose first bytes are the gzip signature `1f 8b` (granted, iamlive, and eilmeldung, both architectures).
- A `.deb` whose data member is `data.tar.gz` (session-manager-plugin 1.2.896.0, both architectures).

## Decision

The Rust port extracts **gzip-compressed and uncompressed** tar archives only, using `tar` and `flate2` with its pure-Rust backend. A `.deb` may carry `data.tar.gz` or `data.tar`.

Any other compression, including xz, bzip2, and zstd, fails closed with a plain error naming the compression and the entry. The check happens after the SHA-256 check and before anything is written.

## Consequences

- No C compression libraries in the dependency tree, so `deny.toml` (#109) starts without them.
- This is a deliberate gap in parity with Python. No catalog artifact uses the dropped formats, so the differential harness (#125, #134) never sees it.
- A future artifact in another format is refused rather than installed. Adding a format then means a new ADR that names the artifact needing it and picks a decoder, preferring a pure-Rust one.
- session-manager-plugin is the entry most likely to hit this. If AWS rebuilds its `.deb` with dpkg's default (`data.tar.xz`) or Ubuntu's (`data.tar.zst`), the next pin update will be refused. The Python version would accept the xz case but not the zstd one, since it doesn't recognize `data.tar.zst`.

## Alternatives considered

- **Keep parity with `r:*`.** No behavior gap, but it adds a C dependency and code paths nothing exercises.
- **gzip plus pure-Rust xz.** Removes the C dependency but still carries an unused decoder. It can be added when an artifact needs it.
