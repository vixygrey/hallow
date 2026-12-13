# Gaming on AMD: the CachyOS kernel and scheduler, Steam with Proton,
# gamescope, and the usual overlays and launchers.
{ inputs, pkgs, ... }:
{
  # Steam is unfree. Allow exactly its packages, nothing else.
  hallow.unfree = [
    "steam"
    "steam-unwrapped"
  ];

  # The CachyOS kernel's binary cache. On the very first build, pass these on
  # the command line too (see README), so the kernel is downloaded, not built.
  nix.settings = {
    extra-substituters = [ "https://cache.lantian.pub/lantian" ];
    extra-trusted-public-keys = [ "lantian:WVGO7vsRMSEN+h7Lp7kv6SAmrkEXgUGbbXm7jMDjBuQ=" ];
  };

  boot.kernelPackages =
    inputs.nix-cachyos-kernel.legacyPackages.${pkgs.stdenv.hostPlatform.system}.linuxPackages-cachyos-latest;

  # sched_ext with LAVD, the latency-focused scheduler CachyOS uses for games.
  services.scx-loader = {
    enable = true;
    config.default_sched = "scx_lavd";
  };

  # AMD graphics: Mesa and RADV come with this, 32-bit included for Proton.
  hardware.graphics = {
    enable = true;
    enable32Bit = true;
  };
  hardware.amdgpu.initrd.enable = true;

  programs.steam = {
    enable = true;
    gamescopeSession.enable = true;
    extraCompatPackages = [ pkgs.proton-ge-bin ];
  };
  programs.gamescope = {
    enable = true;
    capSysNice = true;
  };
  programs.gamemode.enable = true;

  environment.systemPackages = with pkgs; [
    mangohud
    heroic
    protonup-qt
  ];
}
