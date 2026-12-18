# The Framework Desktop (Ryzen AI Max 300).
{ inputs, ... }:
{
  imports = [
    ./hardware-configuration.nix
    # Framework's fixes for this machine. It keeps NixOS's default kernel
    # unless that is too old for this hardware.
    inputs.nixos-hardware.nixosModules.framework-desktop-amd-ai-max-300-series
    ../../modules/common.nix
    ../../modules/estate.nix
    ../../modules/desktop.nix
    ../../modules/dev.nix
  ];

  networking.hostName = "dev-desktop";

  # 64 GB of RAM: the GPU may map up to 48 GiB of it for local models,
  # leaving at least 16 GiB for everything else.
  hallow.circles.ai.gttGiB = 48;

  # Set this to what the installer's generated configuration.nix says,
  # then never change it. It is not the NixOS version you run.
  system.stateVersion = "26.11";
}
