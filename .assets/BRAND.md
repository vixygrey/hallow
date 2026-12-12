# Hallow brand guide

Hallow is part of **the estate**, the shared visual theme for [vixygrey](https://github.com/vixygrey)'s repos. Each repo is a room on the grounds, with its own motif, and all of them share one palette, one type system and one voice.

## Identity

|                      |                                           |
| -------------------- | ----------------------------------------- |
| **Name**             | Hallow                                    |
| **Room**             | _consecrated ground_                      |
| **Tagline**          | A CachyOS workstation, set up in one rite |
| **Glyph**            | 🕯️                                        |
| **Description hook** | 🕯️ Nothing enters uninvited.              |

**Motif.** Five candles of different heights on a stone altar marked with a crimson pentagon, under a crescent moon.

**Why.** Hallowed ground is where the work happens. Hallow prepares the workstation that every other repo is built on.

## Assets

All artwork lives in `.assets/`.

| File                                               | Size                       | Use                                                                                                                                                                                                                                                   |
| -------------------------------------------------- | -------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `hallow-masthead.png`                              | 2400×600 (4:1, 2× density) | Top of the README                                                                                                                                                                                                                                     |
| `hallow-social-preview.png`                        | 1280×640 (2:1)             | Settings → General → Social preview                                                                                                                                                                                                                   |
| `hallow-masthead.svg`, `hallow-social-preview.svg` | Sources                    | Editable artwork. Render with `rsvg-convert -w 2400 -h 600 hallow-masthead.svg -o hallow-masthead.png` and `rsvg-convert -w 1280 -h 640 hallow-social-preview.svg -o hallow-social-preview.png`, with Liberation Serif and Liberation Sans installed. |

README embed:

```html
<p align="center">
  <img src="./.assets/hallow-masthead.png" alt="Hallow — consecrated ground" width="100%" />
</p>
```

Use the PNGs, not SVGs, in READMEs. SVG text depends on the viewer's installed fonts, so it won't look the same everywhere.

## Palette

Hallow's terminal sigils use the full Estate palette in [`theme/palette.json`](../theme/palette.json): the same ground, text and accents below, plus moss, candlelight, wraith cyan and moonlit lilac for syntax and status colors. The table here covers the artwork.

| Role                              | Name       | Hex       |
| --------------------------------- | ---------- | --------- |
| Sky, top                          | Nightshade | `#14060B` |
| Sky, bottom                       | Wine       | `#3D0716` |
| Silhouettes and ground            | Ink        | `#0B0306` |
| Accent: lit windows, rules, glows | Crimson    | `#C2185B` |
| Petals and subtitles              | Blossom    | `#F4B6C2` |
| Titles, moon, candles             | Bone       | `#F6ECE4` |
| Body and tagline text             | Mist       | `#D9C3C8` |

The background is always a vertical gradient from Nightshade to Wine. Crimson is the only saturated color, so keep it to small accents. Blossom petals drift across every piece in small numbers: five or six, never a flurry.

## Typography

| Element    | Typeface                                    | Style                                           |
| ---------- | ------------------------------------------- | ----------------------------------------------- |
| Repo name  | Liberation Serif (fallback: Georgia, serif) | Regular, slight letter-spacing, Bone            |
| Room title | Liberation Serif                            | Italic, wide letter-spacing, Blossom, lowercase |
| Tagline    | Liberation Sans (fallback: sans-serif)      | Regular, Mist                                   |

A thin Crimson rule separates the room title from the tagline.

## Layout

- Text block on the left, motif on the right, ground band along the bottom in Ink.
- Keep the name and motif clear of the outer 40 px. Social previews get cropped at the edges in some places.
- One motif per repo. Don't borrow another room's motif.

## Voice

- Each repo has its own glyph, and its GitHub description always starts with it. 🌸 is reserved for the profile as a whole, not for individual repos.
- After the glyph comes the hook, a short gothic line, then a plain sentence saying what the repo actually is.
- Keep it dry and witty rather than edgy. The aim is "unholy by night," not horror.
- Never let the theme hide technical facts. Commands, APIs and docs stay plain.
- Hallow's own voice and vocabulary (circles, the grimoire, sigils, scrying, binding) live in [CONVENTIONS.md](../CONVENTIONS.md). Machine-readable output never changes for the theme: status words, JSON, exit codes and `ERROR:` prefixes stay plain.

## Don't

- Add new colors, gradients or drop shadows.
- Use emoji inside SVG text (it can render as an empty box on GitHub). Draw a petal instead.
- Use real logos, characters or other people's artwork in estate pieces.
- Stretch the masthead to fit a 2:1 slot. Use the social preview instead.
