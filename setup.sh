#!/usr/bin/env bash
set -euo pipefail
ROOT="$(CDPATH='' cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
if ! command -v cargo >/dev/null 2>&1; then
  printf '%s\n' 'Hallow needs a Rust toolchain to build. Install it with: sudo pacman -S --needed rust' >&2
  exit 2
fi
# Cargo keeps its downloads in the checkout unless you chose a CARGO_HOME, so
# even the first scrying leaves your home untouched. Build output goes to
# stderr, keeping stdout clean for --format json.
export CARGO_HOME="${CARGO_HOME:-$ROOT/target/cargo-home}"
cargo build --quiet --release --locked --manifest-path "$ROOT/Cargo.toml" >&2
exec "$ROOT/target/release/hallow" "$@"
