# The circles: groups of applications you choose together, one toggle each.
# Each host turns on the circles it wants in hosts/<host>/default.nix.
{
  imports = [
    ./desktop.nix
    ./developer.nix
    ./terminal.nix
  ];
}
