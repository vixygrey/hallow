# Scanners and encryption.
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
      (callPackage ../../pkgs/iamlive.nix { })
    ];
  };
}
