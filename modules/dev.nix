# Everything a dev machine gets, whichever one it is. Project toolchains live
# in each repo's own dev shell (flake.nix + .envrc), which direnv loads when
# you cd in.
{ pkgs, user, ... }:
{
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

  # A weekly malware scan of ~/Downloads, which on a dev machine holds what
  # browsers and tools fetched (#286).
  hallow.clamav.enable = true;

  # Framework firmware arrives through fwupd: run `fwupdmgr update`.
  services.fwupd.enable = true;

  # No gh: #186 drops it. Ryoku's own base set still installs it, and
  # removing it from there would mean patching Ryoku.
  environment.systemPackages = with pkgs; [
    just
    hyperfine
    tokei
  ];

  home-manager.users.${user} = {
    programs.direnv = {
      enable = true;
      nix-direnv.enable = true;
    };
  };
}
