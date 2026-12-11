# Hallow identity

**A candle in a warded circle, flanked by sakura in bloom.** Think engraved Dracula-Sakura: a night-violet ground, lilac branches, pink blossoms, one steady flame, and a crescent moon keeping watch. Keep the atmosphere quiet. The artwork can be ornate; the terminal output cannot.

- `hallow-masthead.svg` is the editable artwork. Render it with `rsvg-convert assets/hallow-masthead.svg -o assets/hallow-social.png`, with Noto Serif installed (Noto Serif CJK is an acceptable fallback). The 1280 × 640 PNG is shared by the README and the GitHub social preview.
- `hallow.svg` is the small mark. Use it where the masthead would lose detail.
- The GitHub description leads with 🌸🕯️: 🌸 is the brand mark shared across vixygrey repos, and 🕯️ is Hallow's own icon.

## Voice

The voice and vocabulary live in [CONVENTIONS.md](../CONVENTIONS.md): circles, the grimoire, strangers, sigils, scrying, and binding. Every themed word sits beside its plain meaning. Safety warnings, secrets notices, and destructive steps are stated plainly first.

## Palette

The artwork uses colors from Hallow's own [Dracula-Sakura palette](../theme/palette.json), so the masthead matches the terminal themes it deploys.

| Role              | Color     | Palette key  |
| ----------------- | --------- | ------------ |
| Ground            | `#282a36` | `bg`         |
| Paper hatching    | `#2f3144` | `panel_soft` |
| Medallion         | `#323448` | `panel`      |
| Inner frame       | `#4b4963` | `current`    |
| Title             | `#f8f8f2` | `fg`         |
| Tagline           | `#ddd2f7` | `muted`      |
| Branches, rules   | `#a297cb` | `dim`        |
| Outer frame, ward | `#8a88c7` | `comment`    |
| Ring, moon        | `#d4b2ff` | `lilac`      |
| Blossoms          | `#ff9fe3` | `rose`       |
| Buds, candle      | `#ffc2ec` | `blush`      |
| Flame             | `#ffcf93` | `peach`      |
| Flame core        | `#fff0a8` | `yellow`     |

Never let the theme change machine-readable output: status words, JSON, exit codes, and `ERROR:` prefixes stay plain.
