# Estate, the one source of truth for every colour in this flake.
# The colours live in theme/palette.json, which scripts/check-palette also
# reads to hold every sigil to the palette.
(builtins.fromJSON (builtins.readFile ../theme/palette.json)).colors
