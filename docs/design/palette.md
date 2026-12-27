---
status: built
decisions: [palette]
areas: []
---

# Palette

The [palette](../decisions/palette.md) decision.

- **`theme/palette.json` is generated**, by `gildframe paint json`, and committed. It is never edited by hand; a colour changes in `estate.kdl` first.
- **`theme/gildframe.rev` pins the Gildframe commit** to check against. Gildframe isn't installed on any host: it is a check, not an app.
- **`scripts/check-gildframe` fetches Gildframe at that commit, builds it with `cargo build --locked`**, with the Rust release Gildframe's own `rust-toolchain.toml` names, and runs `gildframe paint json --check theme/palette.json`, so CI's `palette` job fails when the committed file drifts from `estate.kdl`.
  It needs git and rustup, and keeps one build for each commit in `~/.cache/hallow/gildframe`, which CI caches.
- **`scripts/check-palette` loses its exception list**: white, black and the five tints are palette colours now.
- The pin follows Gildframe's `main`: a workflow moves it twice a week ([gildframe-pin](gildframe-pin.md)).
