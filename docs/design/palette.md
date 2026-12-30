---
status: built
decisions: [palette]
areas: []
---

# Palette

The [palette](../decisions/palette.md) decision.

- **`theme/palette.json` is generated**, by `gildframe paint json`, and committed. It is never edited by hand; a colour changes in `estate.kdl` first.
- **`theme/gildframe.release` pins the Gildframe release** to check against: its version, and the SHA-256 of its x86-64 and arm64 binaries. Gildframe isn't installed on any host: it is a check, not an app.
- **`scripts/check-gildframe` downloads that release's archive for the machine** and refuses a binary whose SHA-256 doesn't match the pin, then runs `gildframe paint json --check theme/palette.json` and `gildframe paint noctalia --check theme/noctalia.json`, so CI's `palette` job fails when a committed file drifts from `estate.kdl`.
  It needs curl, sha256sum and tar, and runs only on Linux, on x86-64 or arm64, the platforms Gildframe releases for; it says so anywhere else. Nothing is cached.
- **`scripts/check-palette` loses its exception list**: white, black and the five tints are palette colours now.
- The pin follows Gildframe's releases: a workflow looks for a new one twice a week ([gildframe-pin](gildframe-pin.md)).
