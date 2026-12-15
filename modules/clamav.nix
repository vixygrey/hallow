# ClamAV: a weekly scan for known malware where it usually lands (#286). An
# option, off unless a host turns it on; dev.nix turns it on for the dev
# machines, and gaming leaves it off.
{
  config,
  lib,
  user,
  ...
}:
let
  home = "/home/${user}";

  # Where malware lands on NixOS. Programs live in the read-only /nix/store and
  # /etc is generated, so it settles where something can write.
  homeDirectories = [
    # What browsers and tools fetched.
    "${home}/Downloads"
    # On PATH, ahead of the system's programs.
    "${home}/.local/bin"
    # Run at login: autostart entries and user services.
    "${home}/.config/autostart"
    "${home}/.config/systemd/user"
    # Launcher entries, which can point anywhere.
    "${home}/.local/share/applications"
    # Where sandboxed builds and OMP write their caches and state (ADR-0010).
    "${home}/.local/share/sandbox/home"
  ];
  # Writable by anyone: the classic drop sites. /tmp and /dev/shm empty at
  # each restart, so a weekly scan only sees what is there at the time.
  sharedDirectories = [
    "/tmp"
    "/var/tmp"
    "/dev/shm"
  ];
in
{
  options.hallow.clamav.enable = lib.mkEnableOption ''
    ClamAV: hourly signature updates, and a weekly scan of ~/Downloads, the
    shared temporary folders, and the places in your home that run code at
    login or sit on PATH, reporting what it finds to the journal
    (`journalctl -u clamdscan`). The daemon keeps every signature in memory
    while it runs
  '';

  config = lib.mkIf config.hallow.clamav.enable {
    services.clamav = {
      # clamd, which clamdscan sends files to.
      daemon.enable = true;
      # freshclam, which fetches new signatures.
      updater.enable = true;
      scanner = {
        enable = true;
        interval = "Sun *-*-* 12:00:00";
        scanDirectories = homeDirectories ++ sharedDirectories;
      };
    };

    # A machine that was off at noon on Sunday scans when it next starts.
    systemd.timers.clamdscan.timerConfig.Persistent = true;

    # clamdscan fails on a folder that doesn't exist, so make sure each one in
    # your home does. Empty folders change nothing for the programs that use
    # them.
    home-manager.users.${user} =
      { lib, ... }:
      {
        home.activation.hallowScanDirectories = lib.hm.dag.entryAfter [ "writeBoundary" ] ''
          run mkdir -p ${lib.escapeShellArgs homeDirectories}
        '';
      };
  };
}
