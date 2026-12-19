# ClamAV: a weekly scan for known malware where it usually lands (#286). An
# option, off unless a host turns it on; dev.nix turns it on for the dev
# machines, and gaming leaves it off.
{
  config,
  lib,
  pkgs,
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
    # Where sandboxed builds and OMP write their caches and state, a home for
    # each project (the sandbox decision).
    "${home}/.local/share/sandbox/homes"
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
      # The weekly scan is Hallow's own, below: the module's hands clamdscan
      # whole folders, and clamdscan counts every socket in them as an error,
      # so a clean week in /tmp, which always holds sockets such as X11's,
      # would fail (#298).
      scanner.enable = false;
    };

    # The weekly scan: only regular files go to clamd, so sockets and pipes
    # are never counted as errors, whatever their names. A finding fails the
    # unit, and so does a real error from find or clamdscan; the journal says
    # which. A file that vanishes between find and clamdscan, as temporary
    # files can, still counts as an error.
    systemd.services.clamdscan = {
      description = "ClamAV scan of where malware lands";
      documentation = [ "man:clamdscan(1)" ];
      after = [
        "clamav-daemon.socket"
        "clamav-freshclam.service"
      ];
      requires = [ "clamav-daemon.socket" ];
      wants = [ "clamav-freshclam.service" ];
      path = [
        pkgs.findutils
        config.services.clamav.package
      ];
      script = ''
        set -o pipefail
        find ${lib.escapeShellArgs (homeDirectories ++ sharedDirectories)} -type f -print0 |
          xargs -0 --no-run-if-empty clamdscan --multiscan --fdpass --infected --allmatch
      '';
      serviceConfig = {
        Type = "oneshot";
        Slice = "system-clamav.slice";
      };
    };

    # Noon on Sundays; a machine that was off then scans when it next starts.
    systemd.timers.clamdscan = {
      description = "Weekly ClamAV scan";
      wantedBy = [ "timers.target" ];
      timerConfig = {
        OnCalendar = "Sun *-*-* 12:00:00";
        Persistent = true;
      };
    };

    # find fails on a folder that doesn't exist, so make sure each one in your
    # home does. Empty folders change nothing for the programs that use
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
