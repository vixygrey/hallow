# PLACEHOLDER. Replace this file with the one the installer generates:
#   sudo nixos-generate-config --show-hardware-config > hardware-configuration.nix
# It only exists so the flake evaluates before you install.
{ lib, ... }:
{
  nixpkgs.hostPlatform = lib.mkDefault "x86_64-linux";
  boot.initrd.availableKernelModules = [ "nvme" "xhci_pci" "ahci" "usbhid" "sd_mod" ];
  boot.kernelModules = [ "kvm-amd" ];
  fileSystems."/" = { device = "/dev/disk/by-label/nixos"; fsType = "ext4"; };
  fileSystems."/boot" = { device = "/dev/disk/by-label/boot"; fsType = "vfat"; };
  hardware.cpu.amd.updateMicrocode = lib.mkDefault true;
}
