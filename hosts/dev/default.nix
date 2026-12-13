{ ... }:
{
  imports = [
    ./hardware-configuration.nix
    ../../modules/common.nix
    ../../modules/estate.nix
    ../../modules/ryoku.nix
    ../../modules/dev.nix
  ];

  networking.hostName = "dev";

  # Set this to what the installer's generated configuration.nix says,
  # then never change it. It is not the NixOS version you run.
  system.stateVersion = "26.11";
}
