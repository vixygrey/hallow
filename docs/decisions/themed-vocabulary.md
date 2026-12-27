---
status: accepted
area: voice
scope: repo
---

# Themed vocabulary

Hallow keeps a small themed vocabulary, each word listed with its plain meaning in [CONVENTIONS.md](../../CONVENTIONS.md), over plain language only or themed names for options and commands.
Readers who don't know the theme can follow every document, and tools never meet a themed name.
The cost is care in writing, and a vocabulary that grows slowly.

## Decision

- Every themed phrase sits next to its plain meaning, or the meaning is obvious from context, and the plain word is always fine to use.
- Safety warnings, secrets notices, and destructive steps are stated plainly first.
- Machine-facing text never changes: option and variable names, file paths, commands, and `ERROR:` prefixes stay plain.
- Where the theme may appear at all is set by the estate's [Theme rules](https://github.com/vixygrey/muniment/blob/main/.assets/BRAND.md#theme-rules).

## Options considered

- **A small listed vocabulary (chosen):** Hallow keeps its place in the estate, and every meaning is findable.
- **Plain language only:** simplest to read, but Hallow loses its place in the estate.
- **Themed names for options and commands:** scripts, searches, and others' documentation would stop matching.

## Consequences

A new themed word needs a row in the Vocabulary table before it is used.

## History

- 2026-12-14: first recorded, from [ADR-0002](https://github.com/vixygrey/hallow/blob/19a098a90da6614dac76b2b60c8a5886fb422e0a/docs/decisions/0002-plain-meaning-beside-the-theme.md) (#230).
- 2026-12-19: moved from ADR-0002 to this topic file, with its detail in [design.md](../design/README.md).
- 2026-12-27: Nix option names become option and variable names, because Hallow no longer has a flake (#374); [the old text](https://github.com/vixygrey/hallow/blob/c17fb34d037d3f3b4bfbd61a25fba2083bf6c482/docs/decisions/themed-vocabulary.md).
