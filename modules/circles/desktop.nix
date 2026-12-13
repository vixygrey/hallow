# Desktop applications for documents, books, notes and passwords.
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
    # Obsidian is unfree. Allow exactly it, nothing else.
    hallow.unfree = [ "obsidian" ];

    # Ryoku themes Obsidian through matugen, so it follows Estate too.
    # Vaults, the Bitwarden account and calibre libraries stay yours to set up.
    home-manager.users.${user}.home.packages = with pkgs; [
      libreoffice
      calibre
      bitwarden-desktop
      obsidian
    ];
  };
}
