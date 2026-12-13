# The circles: groups of applications you choose together, one toggle each.
# Each host turns on the circles it wants in hosts/<host>/default.nix.
{
  imports = [
    ./ai.nix
    ./cloud.nix
    ./desktop.nix
    ./developer.nix
    ./other.nix
    ./security.nix
    ./terminal.nix
  ];
}
