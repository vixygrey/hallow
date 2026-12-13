{ user, ... }:
{
  imports = [
    ./hardware-configuration.nix
    ../../modules/common.nix
    ../../modules/estate.nix
    ../../modules/ryoku.nix
    ../../modules/dev.nix
  ];

  networking.hostName = "dev";

  # Ryoku's defaults, keeping Docker and the VM tools, minus the gaming tools,
  # openrgb, songrec and upscale.
  programs.ryoku.optionalApps = [
    "prompt"
    "fastfetch"
    "yazi"
    "cli-tools"
    "pavucontrol"
    "mise"
    "vm"
    "docker"
  ];

  # Ryoku's "vm" app installs quickemu and QEMU; the kvm group gives them
  # hardware acceleration without root.
  users.users.${user}.extraGroups = [ "kvm" ];

  # Ryoku enables Docker but doesn't start it at boot or add you to the
  # docker group, so `docker` needs sudo. Joining the group drops sudo, but
  # makes every process running as you, coding agents included, root-equivalent.
  # users.users.${user}.extraGroups = [ "docker" ];

  hallow.circles = {
    terminal.enable = true;
    desktop.enable = true;
    developer.enable = true;
    cloud.enable = true;
    security.enable = true;
    ai.enable = true;
    other.enable = true;
  };

  # Set this to what the installer's generated configuration.nix says,
  # then never change it. It is not the NixOS version you run.
  system.stateVersion = "26.11";
}
