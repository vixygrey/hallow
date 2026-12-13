# Estate outside the desktop: the text console before login.
# Everything graphical is themed by Ryoku, from the Estate theme in
# home/estate-ryoku.nix.
{ lib, user, ... }:
let
  p = import ../estate/palette.nix;
  hex = c: lib.removePrefix "#" c;
in
{
  # The 16 console colours: black, red, green, yellow, blue, magenta, cyan,
  # white, then the bright set. Same mapping as Hallow's Kitty sigil.
  console.colors = map hex [
    p.panel_soft p.red p.mint p.yellow p.lilac p.rose p.cyan p.fg
    p.comment p.red p.mint p.yellow p.lilac p.blush p.cyan "#ffffff"
  ];

  home-manager.users.${user} = import ../home/estate-ryoku.nix;
}
