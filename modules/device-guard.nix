# Refuses a switch to filesystems this machine doesn't have (#301). With a
# placeholder or another machine's hardware-configuration.nix, a switch goes
# through, makes itself the default boot entry, then waits for disks that never
# appear and drops to emergency mode.
#
# Before every switch, boot and test, each /dev path the configuration mounts,
# swaps on or unlocks must exist. Network shares, tmpfs, swap files and entries
# marked nofail or noauto are left out, since they may be absent by design. An
# unlocked LUKS disk's /dev/mapper path exists on the running system, and a
# nixos-install passes, since the target's disks exist in the installer.
{ config, lib, ... }:
let
  onDev = device: device != null && lib.hasPrefix "/dev/" device;
  required = entry: !(lib.elem "nofail" entry.options) && !(lib.elem "noauto" entry.options);

  # Each line: the device, a tab, and what needs it.
  needs =
    map (fs: "${fs.device}\t${fs.mountPoint}") (
      lib.filter (fs: onDev fs.device && required fs) (lib.attrValues config.fileSystems)
    )
    ++ map (swap: "${swap.device}\tswap") (
      lib.filter (swap: onDev swap.device && required swap) config.swapDevices
    )
    ++ lib.mapAttrsToList (name: luks: "${luks.device}\tthe encrypted disk ${name}") (
      lib.filterAttrs (_: luks: onDev luks.device) config.boot.initrd.luks.devices
    );
in
{
  system.preSwitchChecks.hallowDevices = ''
    missing=()
    while IFS=$'\t' read -r device what; do
      if [ -n "$device" ] && [ ! -e "$device" ]; then
        missing+=("$what needs $device")
      fi
    done <<'HALLOW_DEVICES'
    ${lib.concatStringsSep "\n" needs}
    HALLOW_DEVICES

    if [ "''${#missing[@]}" -eq 0 ]; then
      exit 0
    fi

    echo "ERROR: this configuration's disks aren't on this machine:"
    printf '  %s, which does not exist\n' "''${missing[@]}"
    echo "  Switching would leave the machine waiting for them at the next start, then in emergency mode."
    echo "  The host's hardware-configuration.nix is probably the placeholder or another machine's."
    echo "  Use this machine's own (README step 4), then switch again."
    exit 1
  '';
}
