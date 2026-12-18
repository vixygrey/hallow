{ ... }:
{
  imports = [
    ./hardware-configuration.nix
    ../../modules/common.nix
    ../../modules/estate.nix
    ../../modules/desktop.nix
    ../../modules/gaming.nix
  ];

  networking.hostName = "gaming";

  hallow.circles = {
    terminal.enable = true;
    desktop.enable = true;
  };

  # Set this to what the installer's generated configuration.nix says,
  # then never change it. It is not the NixOS version you run.
  system.stateVersion = "26.11";
}
