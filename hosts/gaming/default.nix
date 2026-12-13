{ ... }:
{
  imports = [
    ./hardware-configuration.nix
    ../../modules/common.nix
    ../../modules/estate.nix
    ../../modules/ryoku.nix
    ../../modules/gaming.nix
  ];

  networking.hostName = "gaming";

  # Ryoku's defaults, minus docker, vm, openrgb, songrec and upscale.
  programs.ryoku.optionalApps = [
    "prompt"
    "fastfetch"
    "yazi"
    "cli-tools"
    "pavucontrol"
    "gamescope"
    "gamemode"
    "mangohud"
    "mise"
  ];

  hallow.circles = {
    terminal.enable = true;
    desktop.enable = true;
  };

  # Set this to what the installer's generated configuration.nix says,
  # then never change it. It is not the NixOS version you run.
  system.stateVersion = "26.11";
}
