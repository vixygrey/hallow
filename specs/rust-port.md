# Rust port and guided-rite TUI

Status: **accepted**. Decision record: [ADR 0001](adr/0001-rust-runtime.md).

This spec covers replacing Hallow's Python runtime (`setup.py`, `archives.py`, `safe_files.py`) with a single Rust binary, then adding a full-screen guided rite built with [ratatui](https://ratatui.rs). The data that defines a rite stays exactly as it is: `catalog/`, `profiles.json`, `dotfiles/`, `theme/`, and `schema/`.

The port is a rewrite of the engine, not of the promises. Every safeguard in [AGENTS.md](../AGENTS.md) and [CONVENTIONS.md](../CONVENTIONS.md) carries over unchanged.

## Goals

1. Hallow runs as one compiled `hallow` binary, still started with `./setup.sh`.
2. A machine set up by the Python version is recognized by the Rust version with **no churn**: no reinstalls, no new conflicts, no rewritten receipts or launchers.
3. Behavior is identical where scripts or people depend on it: flags and aliases, status tokens, JSON reports, exit codes, conflict and trust rules, and every file Hallow writes.
4. The guided rite becomes a real terminal interface: browse circles and apps, inspect strangers, read the scrying, open diffs, and watch the binding as it happens.
5. When the port is finished, the repository has no Python at all, neither at runtime nor in development tooling.

## Non-goals

- New install methods, new catalog fields, or catalog changes.
- Changing what Hallow is allowed to do: preview-first, explicit binding, explicit invitations, preserved old wards, and protected symlinks all stay.
- Prebuilt release binaries in the first cut. That is a later, optional phase ([Phase 7](#phase-7-optional-prebuilt-binaries)).
- A GUI.

## The bootstrap problem

Today `setup.sh` needs only `python3`, which Ryoku already ships. **Ryoku ships `rust` too**: it is in Ryoku's base package set (`system/packages/base.packages`), because several AUR dependencies of the desktop are Rust programs. So a fresh Ryoku machine can build Hallow with nothing installed first. The catalog no longer lists `rust` for the same reason. The toolchain can still be missing if you removed it, or on a host that isn't Ryoku.

| Option                                                                                                                               | For                                                                                                                           | Against                                                                                                                                                           |
| ------------------------------------------------------------------------------------------------------------------------------------ | ----------------------------------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| **A. Build from source.** `setup.sh` runs `cargo build --release --locked`, then execs it.                                           | Code and data always come from the same commit. Crates are pinned and checksummed by `Cargo.lock`. No release infrastructure. | The first build takes a minute or two. A machine whose `rust` was removed needs it back first.                                                                    |
| **B. Download a pinned binary.** `setup.sh` fetches a release asset and checks its SHA-256 against a checksum committed in the repo. | No toolchain needed. Fast first run.                                                                                          | Needs a release pipeline and a follow-up commit to record each checksum. The binary can drift from the checkout unless data is embedded and versions are checked. |
| **C. Both.** Build when `cargo` exists, otherwise download.                                                                          | Best experience everywhere.                                                                                                   | Two paths to maintain and test.                                                                                                                                   |

**Decision: A, with C only if it's ever needed.** Ryoku already provides `cargo`, so building from source costs nothing extra. If `cargo` is missing anyway, `setup.sh` stops and prints the exact command (`sudo pacman -S --needed rust`), the same way it treats a missing `python3` today. It never installs anything itself.

`setup.sh` becomes:

```sh
#!/usr/bin/env bash
set -euo pipefail
ROOT="$(CDPATH='' cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
if ! command -v cargo >/dev/null 2>&1; then
  printf '%s\n' 'Hallow needs a Rust toolchain to build. Install it with: sudo pacman -S --needed rust' >&2
  exit 2
fi
cargo build --quiet --release --locked --manifest-path "$ROOT/Cargo.toml"
exec "$ROOT/target/release/hallow" "$@"
```

Build output goes to stderr, so stdout stays clean for `--format json`.

## Data: embedded at build time

The binary embeds `catalog/*.json`, `profiles.json`, `theme/palette.json`, and the whole `dotfiles/` tree at compile time. A `build.rs` script walks `dotfiles/`, **fails the build** if it finds a symlink (the check that `dotfile_sources()` does today at run time), and declares `rerun-if-changed` for every data path, so editing the catalog or a dotfile triggers a rebuild automatically on the next `./setup.sh`.

Why embed rather than read from the checkout at run time:

- Code and data can never disagree. A binary is a complete, reviewable rite.
- There's no root discovery logic, and no way to point Hallow at a different, unreviewed data directory.
- It makes [Phase 7](#phase-7-optional-prebuilt-binaries) trivial, because a release binary needs no checkout.

`catalog_digest` is computed over the embedded bytes with the same names and the same length-prefixed layout as today (`catalog/core.json`, `catalog/extended.json`), so the digest is unchanged.

## Architecture

One crate with a library and a thin binary, so integration tests can drive the library directly.

```
Cargo.toml, Cargo.lock, rust-toolchain.toml, build.rs, build/data.rs
src/
  main.rs          parse args, run, map errors to exit codes
  rite.rs          main()'s flow, one command at a time
  cli.rs           flags, themed aliases, combination rules, intent
  catalog.rs       load, validate, digest, circles, select, suggest
  files.rs         safe home-file deployment (today's safe_files.py)
  archives.rs      download, tar/deb/raw extraction, renamed copies, receipts, spec digest
  plan.rs          steps, blockers, plan document, inscribe and load
  managers/        pacman, flatpak, pnpm, uv
  theme.rs         dotfile destinations, Ryoku fixed theme, ryogami RPC
  report.rs        vigil, divine, text and JSON printing, label colors
  diff.rs          --scry unified diffs and size limits
  difflib.rs       port of difflib.SequenceMatcher: close matches (and possibly --scry)
  completion.rs    bash and zsh completion scripts
  prompts.rs       plain line-based guided rite (parity phase, then accessibility mode)
  tui/             ratatui guided rite (Phase 6)
  pyfmt.rs         byte-compatible JSON and shell quoting (see Compatibility)
  embedded.rs      catalog, circles, palette, and dotfiles embedded at build time
  env.rs           Env seam, command PATH, shutil.which
  runner.rs        Runner seam and a recording fake
  fetch.rs         Fetcher seam, a fixture fake, and curl downloads (#129)
  console.rs       Console seam and a memory fake
tests/             integration tests and the differential harness
```

### Seams for testing

The Python tests patch `subprocess`, `urllib`, and `HOME`. The Rust design makes those seams explicit, so tests never need global mocking:

- **`Env`**: home directory, `PATH`, environment variables, effective UID, OS-release contents, and machine architecture. Built from the real process in `main.rs` and from fixtures in tests.
- **`Runner` trait**: runs commands, either inheriting stdio or capturing output. The real one uses `std::process::Command`; tests use a recording fake, or real fake executables placed on a temporary `PATH`.
- **`Fetcher` trait**: HTTPS downloads, reporting where a request ended after redirects. The real fetcher runs `curl` (see [Crates](#crates)). Tests serve fixture bytes, including oversized, redirected, and checksum-mismatch cases.
- **`Console`**: stdout, stderr, and TTY detection, so text output and colors can be asserted.

### Crates

The old rule "Python standard library only" becomes **"few, well-known, pinned crates."** Every dependency is locked in `Cargo.lock`, built with `--locked`, and checked in CI by `cargo deny` (advisories, licenses, duplicate versions, and allowed sources: crates.io only).

| Need                  | Crate                                | Notes                                                                                                                                                                                                                                                                                                                                                                                                                                    |
| --------------------- | ------------------------------------ | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Argument parsing      | `clap` (derive)                      | Themed aliases via `visible_alias`. See [CLI parity](#cli-parity) for argparse differences.                                                                                                                                                                                                                                                                                                                                              |
| JSON                  | `serde_json` with `preserve_order`   | Python's dicts keep file order, and that order reaches output (circle memberships, command and blocker order). Byte-exact output still goes through `pyfmt.rs`, which sorts keys. `preserve_order` brings `foldhash`, so `deny.toml` allows Zlib.                                                                                                                                                                                        |
| HTTPS                 | none: `curl`                         | Runs Ryoku's `curl` with `--proto =https --proto-redir =https`, so the first request and every redirect must be HTTPS. Uses the system's OpenSSL and certificate store, and honors `https_proxy`, as urllib does. Hallow streams the body itself to keep the size cap, progress lines, and checksum. Chosen over `ureq` with `rustls`, which needs C crypto (`aws-lc-sys` or `ring`) built from source and licenses outside `deny.toml`. |
| SHA-256               | `sha2`                               |                                                                                                                                                                                                                                                                                                                                                                                                                                          |
| Tar, gzip             | `tar`, `flate2` (pure-Rust backend)  | gzip-compressed and uncompressed tar only; other compressions are refused. Every archive in the catalog is gzip or raw ([ADR 0002](adr/0002-gzip-only-archives.md)).                                                                                                                                                                                                                                                                     |
| Diffs                 | `similar` (`text` feature)           | Unified diffs for `--scry`; whether it matches `difflib.unified_diff` hunk for hunk is decided in #124.                                                                                                                                                                                                                                                                                                                                  |
| "Did you mean"        | none: `difflib.rs`                   | A port of `difflib.SequenceMatcher` and `get_close_matches`. Its Ratcliff/Obershelp ratio and larger-string tie-break differ from LCS-based crates, so a port is the only way to match Python's suggestions exactly.                                                                                                                                                                                                                     |
| Low-level file safety | `rustix` (`fs`, `process`, `system`) | `O_NOFOLLOW`, `O_EXCL`, `O_NONBLOCK`, `access`, `statvfs`, `geteuid`, `uname`.                                                                                                                                                                                                                                                                                                                                                           |
| Temp files            | `tempfile`                           | Same-directory temp files for atomic writes, and temporary download and staging directories.                                                                                                                                                                                                                                                                                                                                             |
| Executable lookup     | none: `env.rs`                       | A port of `shutil.which(path=...)` on POSIX, including its handling of empty and relative `PATH` entries.                                                                                                                                                                                                                                                                                                                                |
| TUI (Phase 6)         | `ratatui`, `crossterm`               |                                                                                                                                                                                                                                                                                                                                                                                                                                          |
| Dev only              | `assert_cmd`, `predicates`, `insta`  | Black-box CLI tests and TUI snapshot tests.                                                                                                                                                                                                                                                                                                                                                                                              |

Standard library covers the rest: Unix-socket JSON-RPC to ryogami (`std::os::unix::net`), file locks (`File::try_lock`, stable since Rust 1.89), terminal detection (`IsTerminal`), hard links, renames, and `fsync`. The `.deb` `ar` container and the flatpak `repo/config` keyfile stay hand-parsed, as they are today.

The minimum supported Rust version tracks Arch's `rust` package, pinned in `rust-toolchain.toml` for development and CI.

## Compatibility requirements

These are the places where "close enough" would cause churn or break safety. Each one gets a dedicated golden test whose expected bytes come from the current Python implementation.

### Byte-identical files Hallow writes

| Artifact                                      | Today                                                                                      | Rust requirement                                                                                                                                                                                                                                       |
| --------------------------------------------- | ------------------------------------------------------------------------------------------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| Archive launchers in `~/.local/bin/`          | `#!/bin/sh\nexec <shlex.quote(path)> "$@"\n`                                               | Reproduce Python's `shlex.quote` exactly: leave the value unquoted if it only contains `[A-Za-z0-9_@%+=:,./-]`, otherwise wrap it in `'…'` with `'` written as `'"'"'`. A different quoting style would turn every launcher into a preserved conflict. |
| Receipts in `~/.local/state/hallow/receipts/` | `json.dumps(receipt, sort_keys=True) + "\n"` (separators `", "` and `": "`, ASCII-escaped) | Write the same bytes so re-saving a receipt is a no-op. Parsing accepts any valid JSON.                                                                                                                                                                |
| Deployment `spec` digest in receipts          | SHA-256 of `json.dumps(identity, sort_keys=True, separators=(",", ":"))`                   | Same canonical form, including `ensure_ascii` escaping (`\uXXXX`, with surrogate pairs above the BMP). If this drifts, every archive app looks out of date.                                                                                            |
| `catalog_digest`                              | Length-prefixed (8-byte big-endian) name and content chunks, SHA-256                       | Same algorithm over the embedded bytes.                                                                                                                                                                                                                |
| Dotfiles and backups                          | Repository bytes; backups under `backups/<uuid4 hex>/`                                     | Same bytes and modes. Any random 32-hex-digit directory name is fine.                                                                                                                                                                                  |

All of this lives in `pyfmt.rs`: a sorted-key JSON writer with both Python separator styles and ASCII escaping, plus `quote` and `join` that match `shlex`.

### Safe-file semantics (`files.rs`)

A line-for-line port of `safe_files.py`:

- Paths are relative, never absolute, never `..`, never `.`.
- Every parent below home is checked: a symlink anywhere refuses the write (`protected`), and a non-directory parent is an error.
- Status values are exactly `create`, `unchanged`, `mode`, `replace`, `preserve`, and `protected`.
- Reads use `O_NOFOLLOW` and reject non-regular files. Bounded reads add `O_NONBLOCK` and size limits.
- New files are written to a same-directory temp file, `fsync`ed, then **hard-linked** into place, so a racing creator makes the link fail rather than being overwritten.
- Replacements back up the original with `O_EXCL | O_NOFOLLOW`, re-read the destination to confirm it didn't change, then rename the temp file over it.
- Directories are created with mode `0700`.

### Archive safety (`archives.rs`)

- HTTPS only, before and after redirects. 512 MiB download cap, 2 GiB expanded cap, SHA-256 verified before any payload is used.
- Tar members: relative paths only, no duplicates, only files, directories, symlinks, and hard links. Links must resolve inside the archive and end at a regular file. Cycles and absolute targets are refused. Internal links become regular copies, and the executable bit maps to `0755` or `0600`.
- `.deb`: hand-parsed `ar` container; only a `data.tar.gz` or `data.tar` member is used.
- Compression: gzip or none. xz, bzip2, and zstd fail closed with a plain error after the SHA-256 check and before anything is written ([ADR 0002](adr/0002-gzip-only-archives.md)).
- `raw`: a single file with a checked relative filename.
- `copies`: renamed byte-for-byte copies of a payload member (Granted's `assumego`), with a missing source or a duplicate path refused. The deployment identity includes `copies` only for entries that declare it.
- Receipt identity versions 0 and 1, and the `receipt-migrate` step, work exactly as they do now.

### Plans

`--inscribe` and `--bind-plan` keep today's structure and rules: exact key sets, sorted unique lists, a 64-hex catalog digest, replanning under the lock, and rejection when the digest or selection doesn't match. The schema version goes from **4 to 5**, so a plan inscribed by the Python version is refused with "Unsupported plan schema". Plans are short-lived and tied to a catalog digest anyway, so this is the honest choice. The document bytes stay `indent=2`, sorted keys, and a trailing newline.

### Reports and output

- Status tokens and their ANSI colors (from `_LABEL_COLORS`) are unchanged, and color is used only on a TTY. `NO_COLOR` is honored as a new nicety.
- The JSON for `--vigil`, `--divine`, `--grimoire --format json`, and plan output keeps the same keys and value types, pretty-printed with sorted keys.
- Themed messages match [CONVENTIONS.md](../CONVENTIONS.md) word for word, including the summary line ("The scrying shows N actions, …") and "The rite is sealed. 🕯️".
- `--scry` output matches `difflib.unified_diff` (`--- current/<path>`, `+++ desired/<path>`, `@@` hunks with 3 lines of context), plus the custom `\ No newline at end of file` line and the 64 KiB per-file and 256 KiB total limits.
- Exit codes stay `0`, `2`, `3`, and `130`. Errors print `ERROR: <message>` to stderr.

### CLI parity

Every flag and themed alias keeps its name, arity, comma-and-repeat behavior, and the mutual-exclusion and combination errors `main()` enforces today. Two argparse quirks are decided explicitly:

- **Prefix abbreviations** (`--prof` for `--profile`): argparse accepts them silently, and the docs never mention them. The Rust version **drops them**. Unique-prefix matching becomes fragile next to aliases like `--bind` and `--bind-plan`.
- **Usage errors** keep exit code `2` and print to stderr, but the wording becomes clap's own.

Completion scripts stay hand-written, as now, so `--summon`, `--invite`, and the other value-taking flags keep completing catalog IDs and circle names.

## Test migration

The 80 Python tests are behavior specifications. Each file maps to a Rust test module, and none are dropped:

| Python file                | Tests | Rust home                                                          |
| -------------------------- | ----- | ------------------------------------------------------------------ |
| `test_safety.py`           | 36    | `files.rs`, `plan.rs`, `cli.rs` unit tests, plus `tests/safety.rs` |
| `test_config_diff.py`      | 12    | `tests/scry.rs`                                                    |
| `test_interactive.py`      | 12    | `prompts.rs` tests, then TUI state tests in Phase 6                |
| `test_receipt_identity.py` | 11    | `archives.rs` unit tests, with golden digests from Python          |
| `test_pnpm_setup.py`       | 6     | `managers/pnpm.rs` tests                                           |
| `test_receipt_setup.py`    | 3     | `tests/receipts.rs`                                                |

The font, python-helper, npm and AUR install methods were removed from the Python version before the port (#104), so none of them are ported.

`scripts/validate-palette.py` became a Rust integration test (`tests/palette.rs`, #136) using the `toml` and `plist` crates as dev-dependencies, so development needs no Python either.

### Differential harness

While both implementations exist, `tests/differential.rs` runs Python and Rust side by side against identical temporary homes and fake `PATH` tools, and compares stdout, stderr, exit codes, and every file written, byte for byte. The matrix covers:

- `--grimoire` (text and JSON) for every circle, plus `--validate-catalog`
- preview of each circle, `--apps-only`, `--theme-only`, and with `--quiet`
- invited and uninvited strangers, banishment, unknown IDs with suggestions
- `--vigil` and `--divine` in JSON
- `--scry` on created, unchanged, differing, and no-trailing-newline files
- `--inscribe` (the plan bytes, apart from the schema version)
- every combination error
- pre-seeded homes: existing receipts (v0 and v1), launchers, renamed copies, old wards, symlinked parents

Binding is compared in `tests/differential_bind.rs` (#134). Python's `main()` refuses to bind off Ryoku, so a small driver runs `Setup.apply()` and Rust runs `Binding::bind()` in-process, against a synthetic catalog with fixture downloads and stateful fake package managers that record every call. It covers a fresh machine, a home Python set up (Rust must change nothing), a lived-in home with replacements, symlinks, and a version 0 receipt, and the failures: a failing install, a tampered download, an uninvited stranger, and a taken launcher.

Zero differences is the cutover gate. The harness is deleted along with the Python code.

## Phases

Each step within a phase is its own issue and its own pull request, made of atomic commits and merged with rebase-merge only (see the Git section of [CONVENTIONS.md](../CONVENTIONS.md)). `./scripts/verify` and CI stay green after every commit, and Python remains the shipped rite until Phase 5.

### Phase 1: scaffold

`Cargo.toml`, `rust-toolchain.toml`, `build.rs` with embedded data, empty modules, and CI jobs for `cargo fmt --check`, `cargo clippy -D warnings`, `cargo test --locked`, and `cargo deny`. Dependabot gains the `cargo` ecosystem. `setup.sh` is unchanged.

### Phase 2: foundations

`files.rs`, `pyfmt.rs`, `catalog.rs` (load, validate, digest, circles, select, suggestions), and `cli.rs`, with golden tests against Python output. Then `--validate-catalog`, `--grimoire`, and `--completion` work end to end.

### Phase 3: read-only rite

Planner, managers' _detection_ side, `--divine`, `--vigil`, text and JSON scrying, `--scry`, and `--inscribe`. The differential harness lands here and covers everything read-only.

### Phase 4: binding

The setup lock, replan-under-lock, every install method (pacman, flatpak, pnpm, uv, archive), archives and renamed copies, receipts and migration, delta config, the bat cache, fixed theme over ryogami, the Vulkan check, and `--bind-plan`. Command output streams through with stdio inherited, so `sudo` prompts work exactly as they do today.

### Phase 5: cutover

- The plain line-based guided rite (`prompts.rs`) reaches parity with today's prompts.
- `setup.sh` switches to the Rust build.
- Real-machine acceptance on Ryoku: identical preview output from both implementations on the same machine; a fresh-machine binding; and a binding on a machine set up by the Python version, which must report everything `INSTALLED` or `UNCHANGED` and rewrite nothing.
- Python runtime, Python tests, the differential harness, `pyproject.toml`, `uv.lock`, and the Python CI steps are removed. AGENTS.md, CONVENTIONS.md, README, and the consecration runbook are updated.

### Phase 6: the guided rite as a TUI

See [the TUI section](#the-guided-rite-tui) below. It's built on the same planner, so it adds no new way to change the machine.

### Phase 7 (optional): prebuilt binaries

A tag-triggered workflow builds `x86_64` (and optionally `aarch64`) binaries with embedded data, publishes them with SHA-256 checksums and GitHub artifact attestations, and records each checksum in the repo. `setup.sh` downloads and verifies a binary when `cargo` is missing, which is option C from the bootstrap table.

## The guided rite TUI

Running `./setup.sh` with no arguments on a terminal, or with `--interactive`, opens a full-screen rite. Everything it does goes through the same planner and the same binding code as the plain CLI. The TUI only collects choices and displays results.

### Screens

1. **Circles.** A list of circles with app counts. Expanding one shows its apps with method, source, and notes. Space toggles a circle; inside a circle you can summon or banish individual apps. A side pane shows the details of the highlighted app.
2. **Sigils.** Deploy managed configuration or not, with the list of files and their destinations.
3. **Strangers at the threshold.** One card per third-party source: source URL, package, notes, and which circles brought it in. Each starts uninvited. Inviting is a deliberate keypress per stranger. There is no "invite all".
4. **Scrying.** The full plan, grouped by state (`INSTALL`, `CREATE`, `PRESERVE`, `BLOCKED`, and so on) with counts. Blockers are pinned at the top with their remediation. Selecting a preserved file opens its diff in a pager, under the same secrets warning `--scry` shows. Breaking a ward from here needs its own confirmation per file.
5. **Binding.** Asks "Bind the rite now?" with **No** focused by default and the action count shown. It's unavailable while blockers exist.
6. **The rite in progress.** A step list with live states, download progress bars, and a scrolling log of command output. It ends with the sealed message, or the preserved-ward summary, and the exit code.

Help (`?`) and quit (`q`, with confirmation once binding has started) are always available. Quitting before binding changes nothing.

### Rules

- **Same engine.** The TUI never builds commands or writes files itself. It calls the planner, then `apply`.
- **No new apply path.** Binding happens only after an explicit confirm on the binding screen, exactly mirroring `--bind`. The default answer is always No.
- **sudo prompts.** Before running any command that may prompt, the TUI leaves the alternate screen and restores the normal terminal, so prompts appear as they do today. It redraws afterwards, while the scrolling log keeps the history. `sudo -v` is never run on your behalf.
- **Terminals only.** The TUI starts only when stdin and stdout are both TTYs and the terminal is at least 80 × 24. Otherwise Hallow falls back to the plain guided rite.
- **Accessible fallback.** `--plain` keeps the line-based prompts for screen readers, very small terminals, and anyone who prefers them. `NO_COLOR` is honored.
- **Never color alone.** Focus and state always have a visible marker or label as well as a color.
- **Estate by default.** The palette comes from `theme/palette.json` (lilac focus, rose accents, mint success, peach warnings) and degrades to the terminal's 16 colors when truecolor isn't available.
- **The voice.** Headings and prompts use the Hallow vocabulary, always next to the plain meaning, as the rest of Hallow does.

### TUI architecture and tests

The TUI is an explicit state machine (`tui/state.rs`) holding the selection, invitations, plan, and focus, with pure `update(state, event) -> state` transitions and separate rendering (`tui/view/*`). State transitions are unit-tested without a terminal. Rendering is snapshot-tested with ratatui's `TestBackend` and `insta`. An end-to-end test drives scripted key events through the whole rite against fake managers and asserts that declining at the binding screen leaves the temporary home untouched.

## Acceptance criteria

The port is done when all of these are true:

- [ ] Every behavior covered by the 80 Python tests has a Rust test, and they pass.
- [ ] The differential harness shows zero differences across its matrix before Python is removed.
- [ ] Golden tests prove byte-identical launchers, receipts, spec digests, and catalog digest.
- [ ] On a real Ryoku machine set up by the Python version, the Rust rite reports nothing to install, writes nothing, and exits `0`.
- [ ] A fresh Ryoku machine binds the `terminal` circle end to end.
- [ ] `./scripts/verify` runs only Rust, shell, and Prettier checks, and passes in CI.
- [ ] AGENTS.md, CONVENTIONS.md, README, the non-interactive guide, and the consecration runbook describe the Rust version.
- [ ] The TUI completes the guided rite, falls back to the plain prompts off a TTY or with `--plain`, and declining to bind changes nothing.

## Open questions

1. **xz and bzip2:** decided in [ADR 0002](adr/0002-gzip-only-archives.md): gzip only, with no C compression libraries. Other formats are added when an artifact needs them.
2. **Install a `hallow` command?** For example, a managed `~/.local/bin/hallow` launcher pointing at the built binary, so the rite can run from anywhere. Out of scope unless wanted.
3. **Phase 7 timing:** only if setup on a host without a Rust toolchain turns out to matter.
