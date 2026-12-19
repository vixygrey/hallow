# The desktop on every host: Hyprland as the compositor, Noctalia as the
# shell, and Noctalia Greeter at login, all from nixpkgs (the desktop decision). Home
# Manager configures Hyprland and Noctalia, in home/desktop.nix.
{
  config,
  lib,
  pkgs,
  user,
  ...
}:
let
  p = import ../estate/palette.nix;
  greeter = config.services.displayManager.noctalia-greeter.package;
in
{
  # Hyprland, its session and its portal. Home Manager writes its config.
  programs.hyprland.enable = true;

  # Open and Save dialogs, and the settings portal, for apps the Hyprland
  # portal doesn't serve.
  xdg.portal.extraPortals = [ pkgs.xdg-desktop-portal-gtk ];

  # Login: greetd runs Noctalia Greeter, in Estate's colours. Its keys are the
  # ones the greeter's own example reads; the palette mirrors Noctalia's
  # (home/desktop.nix).
  services.displayManager.noctalia-greeter = {
    enable = true;
    settings = {
      session.default = "hyprland";
      appearance = {
        scheme = "Synced";
        theme_mode = "dark";
        font_family = "Linux Libertine O";
        palette = {
          primary = p.lilac;
          on_primary = p.bg;
          secondary = p.blush;
          on_secondary = p.bg;
          tertiary = p.rose;
          on_tertiary = p.bg;
          error = p.red;
          on_error = p.bg;
          surface = p.bg;
          on_surface = p.fg;
          surface_variant = p.panel;
          on_surface_variant = p.muted;
          outline = p.selection;
          shadow = p.black;
          hover = p.current;
          on_hover = p.fg;
        };
      };
    };
    cursorTheme = {
      package = pkgs.bibata-cursors;
      name = "Bibata-Modern-Ice";
    };
  };
  # The greeter lists the sessions in XDG_DATA_DIRS, and greetd starts it with
  # an almost empty environment, so point it at the sessions NixOS installs:
  # Hyprland, and Steam's gamescope session on gaming.
  services.greetd.settings.default_session.command =
    "${lib.getExe' pkgs.coreutils "env"} "
    + "XDG_DATA_DIRS=${config.services.displayManager.sessionData.desktops}/share "
    + "${lib.getExe' greeter "noctalia-greeter-session"}";

  # The keyring, unlocked by your login password, with its SSH agent
  # (modules/common.nix exports SSH_AUTH_SOCK for it).
  services.gnome.gnome-keyring.enable = true;
  security.pam.services.greetd.enableGnomeKeyring = true;

  # What Noctalia's bar and control center read: Bluetooth, power profiles
  # and the battery. NetworkManager is in modules/common.nix.
  hardware.bluetooth.enable = true;
  services.power-profiles-daemon.enable = true;
  services.upower.enable = true;

  # Drives, phones and network shares in Nautilus, and GTK's settings store.
  services.gvfs.enable = true;
  services.udisks2.enable = true;
  programs.dconf.enable = true;

  # The Estate shell's serif, the terminal's Nerd Font, and Noto for
  # everything else, emoji and CJK included.
  fonts.packages = with pkgs; [
    libertine
    nerd-fonts.jetbrains-mono
    noto-fonts
    noto-fonts-color-emoji
    noto-fonts-cjk-sans
  ];

  environment.systemPackages = with pkgs; [
    nautilus
    mpv
    pavucontrol
    wl-clipboard
    brightnessctl
    playerctl
  ];

  home-manager.users.${user}.imports = [ ../home/desktop.nix ];
}
