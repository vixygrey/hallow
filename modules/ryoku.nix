# The Ryoku desktop, owned by Ryoku: Hyprland (and niri, MangoWM), the shell,
# bars, launcher, Hub, lock screen, SDDM theme and matugen app theming.
# This flake adds Estate on top as a Ryoku theme and rice (home/estate-ryoku.nix).
{ inputs, pkgs, user, ... }:
{
  imports = [ inputs.ryoku.nixosModules.default ];

  # Ryoku installs apple-cursor for the Hub's cursor picker, and nixpkgs marks
  # it unfree. Ryoku allows it with an allowUnfreePredicate at mkDefault, which
  # the predicate hallow.unfree builds replaces, so Hallow names it here.
  hallow.unfree = [ "apple_cursor" ];

  programs.ryoku = {
    enable = true;
    defaultCompositor = "hyprland";
    # Ryoku's zsh integration: its Starship prompt and terminal helpers, added
    # system-wide. It leaves ~/.zshrc to Home Manager.
    shell = "zsh";
    # The flake that `ryoku update` and the Hub's Update button would change.
    # Don't use either: Ryoku's updates arrive through Hallow's flake.nix and
    # flake.lock (ADR-0012, ADR-0017). flake.nix pins Ryoku to a commit, so they
    # find nothing newer to lock, but this Ryoku still rebuilds and switches
    # without a preview (#312).
    updateFlake = "/home/${user}/nixos-config";
    # Ryoku's browser option offers only Chromium or Firefox, so it stays unset
    # and Zen comes from home/zen.nix, set as the default browser there.

    # Ryoku's optional apps are set per host, in hosts/<host>/default.nix.
  };

  # The Estate shell uses a serif; Kitty keeps its Nerd Font.
  fonts.packages = [
    pkgs.libertine
    pkgs.nerd-fonts.jetbrains-mono
  ];
}
