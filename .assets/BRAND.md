# Hallow brand guide

Hallow is a room in **the estate**, the shared visual theme across [vixygrey](https://github.com/vixygrey)'s repositories.
Each project has its own glyph, room, and motif.
All of them share one palette, one type system, and one voice, set in the estate's [master guide](https://github.com/vixygrey/muniment/blob/main/.assets/BRAND.md).

## Identity

|                      |                                                    |
| -------------------- | -------------------------------------------------- |
| **Name**             | Hallow                                             |
| **Room**             | _consecrated ground_                               |
| **Tagline**          | A Ryoku on NixOS machine, consecrated in one flake |
| **Glyph**            | 🕯️                                                 |
| **Description hook** | 🕯️ Nothing enters uninvited.                       |

**Motif.**
Five candles of different heights on a Gothic stone altar marked with a crimson pentagram, under a crescent moon, with petals falling.

**Why.**
Hallowed ground is where the work happens.
Hallow prepares the workstation that every other repo is built on.

## Assets

All artwork lives in `.assets/`.

| File                        | Size                  | Use                                 |
| --------------------------- | --------------------- | ----------------------------------- |
| `hallow-masthead.jpeg`      | 3061×1312 (about 7:3) | Top of the README                   |
| `hallow-social-preview.png` | 1280×640 (2:1)        | Settings → General → Social preview |

README embed:

```html
<img
  src=".assets/hallow-masthead.jpeg"
  alt="hallow, consecrated ground: a Ryoku on NixOS machine, consecrated in one flake. Five candles burn on a Gothic stone altar marked with a crimson pentagram, under a crescent moon and falling petals."
  width="100%"
/>
```

Both images are finished artwork, with the text drawn in.
To change the tagline, redraw them.

## Palette, typography, and layout

Hallow's terminal sigils draw from the Estate palette in [`theme/palette.json`](../theme/palette.json), which other rooms read too.
The artwork's palette, typography, and layout rules live only in the [master guide](https://github.com/vixygrey/muniment/blob/main/.assets/BRAND.md).
Don't copy them here, so they can't drift.

## Voice

- Follow the master guide's Voice section, and the estate's [Theme rules](https://github.com/vixygrey/muniment/blob/main/.assets/BRAND.md#theme-rules) for where the theme may appear.
- Hallow's own voice and vocabulary (circles, sigils, vestments) live in [CONVENTIONS.md](../CONVENTIONS.md). Option names, paths and commands never change for the theme.
