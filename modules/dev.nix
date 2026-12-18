# Everything a dev machine gets, whichever one it is. Project toolchains live
# in each repo's own dev shell (flake.nix + .envrc), which direnv loads when
# you cd in.
{ pkgs, user, ... }:
{
  # Docker, started when something first uses its socket rather than at boot.
  # You aren't in the docker group, so `docker` needs sudo. Joining the group
  # drops sudo, but makes every process running as you, coding agents
  # included, root-equivalent.
  # users.users.${user}.extraGroups = [ "docker" ];
  virtualisation.docker = {
    enable = true;
    enableOnBoot = false;
  };

  # The kvm group gives quickemu and QEMU (below) hardware acceleration
  # without root.
  users.users.${user}.extraGroups = [ "kvm" ];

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

  environment.systemPackages = with pkgs; [
    quickemu
    qemu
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
