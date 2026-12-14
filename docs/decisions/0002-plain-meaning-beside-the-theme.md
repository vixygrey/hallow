# ADR-0002: Hallow keeps a small themed vocabulary, and every themed word has its plain meaning beside it

**Status:** Accepted
**Date:** 2026-12-14, in UTC
**Refs:** [#94](https://github.com/vixygrey/hallow/issues/94), [#95](https://github.com/vixygrey/hallow/pull/95), the estate's [Theme rules](https://github.com/vixygrey/vixygrey/blob/main/.assets/BRAND.md#theme-rules)

## Context

Hallow is a room in the estate, and its documents speak in the room's voice: a careful witch who is also a careful sysadmin.
A themed word nobody can decode costs the reader time, and a themed option name, path, or error prefix breaks scripts and searches.
The rename to Hallow (#95, 2026-12-11) introduced the vocabulary and voice, and CONVENTIONS.md has held them since.
This record writes down that decision; it changes nothing.

## Decision

- Hallow's own words (circle, sigils, vestments, scry, old ward, consecration) are listed with their plain meanings in the Vocabulary table in [CONVENTIONS.md](../../CONVENTIONS.md), and the plain word is always fine to use.
- Every themed phrase sits next to its plain meaning, or the plain meaning is obvious from context.
- Safety warnings, secrets notices, and destructive steps are stated plainly first.
- Machine-facing text never changes for the theme: Nix option names, file paths, commands, and `ERROR:` prefixes stay plain.
- Where the theme may appear at all is set by the estate's Theme rules in the master guide, not here.

## Consequences

Readers who don't know the theme can follow every document, and tools never meet a themed name.
A new themed word needs a row in the Vocabulary table before it is used, so the vocabulary grows slowly.
Writing in the voice while keeping every plain meaning nearby takes more care than plain prose.

## Alternatives considered

- **Plain language only:** simplest to read, but Hallow loses its place in the estate.
- **Themed names for options and commands too:** more immersive, but scripts, searches, and other people's documentation would stop matching.
