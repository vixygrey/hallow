# Scanners, encryption, and tools for keeping secrets out of plain files.
{
  config,
  lib,
  pkgs,
  user,
  ...
}:
{
  options.hallow.circles.security.enable = lib.mkEnableOption "the security circle";

  config = lib.mkIf config.hallow.circles.security.enable {
    home-manager.users.${user}.home.packages = with pkgs; [
      trivy
      gitleaks
      ssh-audit
      age
      # fido2-token, to list a hardware security key and set its PIN, for SSH
      # keys that live on the device (README, Keeping secrets).
      libfido2
      # secret-tool, to keep API keys in the keyring instead of a plain file.
      libsecret
      (callPackage ../../pkgs/iamlive.nix { })
    ];
  };
}
