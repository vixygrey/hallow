# Desktop applications for documents, books and passwords.
{
  config,
  lib,
  pkgs,
  user,
  ...
}:
{
  options.hallow.circles.desktop.enable = lib.mkEnableOption "the desktop circle";

  config = lib.mkIf config.hallow.circles.desktop.enable {
    # The Bitwarden account and calibre libraries stay yours to set up.
    home-manager.users.${user}.home.packages = with pkgs; [
      libreoffice
      calibre
      bitwarden-desktop
    ];
  };
}
