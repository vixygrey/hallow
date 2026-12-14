# The Ryoku desktop, owned by Ryoku: Hyprland (and niri, MangoWM), the shell,
# bars, launcher, Hub, lock screen, SDDM theme and matugen app theming.
# This flake adds Estate on top as a Ryoku theme and rice (home/estate-ryoku.nix).
{ inputs, pkgs, user, ... }:
{
  imports = [ inputs.ryoku.nixosModules.default ];

  programs.ryoku = {
    enable = true;
    defaultCompositor = "hyprland";
    # Ryoku's zsh integration: its Starship prompt and terminal helpers, added
    # system-wide. It leaves ~/.zshrc to Home Manager.
    shell = "zsh";
    # The Hub's update page advances the `ryoku` input of this flake.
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
