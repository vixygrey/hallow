# Hallow brand guide

Hallow is a room in **the estate**, the shared visual theme across [vixygrey](https://github.com/vixygrey)'s repositories.
Each project has its own glyph, room, and motif.
All of them share one palette, one type system, and one voice, set in the estate's [master guide](https://github.com/vixygrey/muniment/blob/main/.assets/BRAND.md).

## Identity

|                      |                              |
| -------------------- | ---------------------------- |
| **Name**             | Hallow                       |
| **Room**             | _the threshold_              |
| **Tagline**          | Nothing enters uninvited.    |
| **Glyph**            | 🕯️                           |
| **Description hook** | 🕯️ Nothing enters uninvited. |

**Motif.**
Candles with leaf-green flames on the doorstep of an arched doorway, under a crescent moon.

**Why.**
The threshold is where a machine enters the estate.
Hallow prepares the workstation that every other repo is built on.

## Assets

All artwork lives in `.assets/`.

| File                                               | Size                       | Use                                 |
| -------------------------------------------------- | -------------------------- | ----------------------------------- |
| `hallow-masthead.png`                              | 2400×600 (4:1, 2× density) | Top of the README                   |
| `hallow-social-preview.png`                        | 1280×640 (2:1)             | Repository settings, social preview |
| `hallow-masthead.svg`, `hallow-social-preview.svg` | Sources                    | What `frame` draws                  |

[Gildframe](https://github.com/vixygrey/gildframe) draws them with `gildframe frame --motif hallow`.
Redraw them, from the repository's root, with:

```sh
gildframe frame --motif hallow --name Hallow --room "the threshold" --tagline "Nothing enters uninvited." > .assets/hallow-masthead.svg
gildframe frame --motif hallow --name Hallow --room "the threshold" --tagline "Nothing enters uninvited." --png > .assets/hallow-masthead.png
gildframe frame --size social --motif hallow --name Hallow --room "the threshold" --tagline "Nothing enters uninvited." > .assets/hallow-social-preview.svg
gildframe frame --size social --motif hallow --name Hallow --room "the threshold" --tagline "Nothing enters uninvited." --png > .assets/hallow-social-preview.png
```

Use the PNGs, not the SVGs, in READMEs, because SVG text depends on the viewer's installed fonts.

README embed:

```html
<img
  src=".assets/hallow-masthead.png"
  alt="Hallow, the threshold: a masthead Gildframe drew, with candles burning leaf-green flames on the doorstep of an arched doorway under a crescent moon, in a deep sage-green night sky, petals drifting, and the tagline: Nothing enters uninvited."
  width="100%"
/>
```

## Palette, typography, and layout

Hallow's terminal sigils draw from the Estate palette in [`theme/palette.json`](../theme/palette.json), which other rooms read too.
The artwork's palette, typography, and layout rules live only in the [master guide](https://github.com/vixygrey/muniment/blob/main/.assets/BRAND.md).
Don't copy them here, so they can't drift.

## Voice

- Follow the master guide's Voice section, and the estate's [Theme rules](https://github.com/vixygrey/muniment/blob/main/.assets/BRAND.md#theme-rules) for where the theme may appear.
- Hallow's own voice and vocabulary (circles, sigils, vestments) live in [CONVENTIONS.md](../CONVENTIONS.md). Option names, paths and commands never change for the theme.
