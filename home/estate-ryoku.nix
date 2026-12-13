# Estate inside Ryoku, declared:
# - the Estate colour theme, as a Ryoku user theme (Noctalia-format scheme.json),
#   which matugen fans out to every app Ryoku themes;
# - the Estate rice: fonts, Hyprland window look, and the lock screen choice;
# - an optional Estate lock screen skin, installed as real files;
# - a login service that applies the rice, then the theme, whenever either changes.
{ config, lib, pkgs, ... }:
let
  p = import ../estate/palette.nix;

  # Ryoku's user-theme format: a dark block of Material roles. The mapping
  # follows Hallow's Ryoku roles: primary lilac, tertiary rose, surfaces from
  # bg and panel, outline from selection.
  scheme = {
    dark = {
      mPrimary = p.lilac;
      mOnPrimary = p.bg;
      mSecondary = p.blush;
      mOnSecondary = p.bg;
      mTertiary = p.rose;
      mOnTertiary = p.bg;
      mError = p.red;
      mOnError = p.bg;
      mSurface = p.bg;
      mOnSurface = p.fg;
      mSurfaceVariant = p.panel;
      mOnSurfaceVariant = p.muted;
      mOutline = p.selection;
      mShadow = "#000000";
    };
  };

  meta = {
    label = "Estate";
    provider = "local";
  };

  # A rice applies only the keys it carries and leaves the rest alone, so this
  # one stays small: colour mode, fonts, window look, lock screen. Bar style,
  # widget layout and the dock stay whatever you pick in the Hub.
  hasLockSkin = builtins.pathExists ../estate/lockscreen/estate/Main.qml;
  rice = {
    schema = 1;
    slug = "estate";
    name = "Estate";
    author = "vixygrey";
    blurb = "Wine, blossom and crimson. Nothing enters uninvited.";
    color = {
      # "fixed" keeps the palette off the wallpaper. The palette itself comes
      # from the Estate theme, selected after the rice (see the service below).
      mode = "fixed";
      themeApps = true;
    };
    assets = lib.optionalAttrs hasLockSkin { lock = "estate"; };
    look = {
      shell = {
        fontFamily = "JetBrainsMono Nerd Font";
        terminalFontFamily = "JetBrainsMono Nerd Font";
        fontSize = 11;
      };
      hypr.appearance = {
        borderFollowsPalette = true;
        borderSize = 2;
        rounding = 6;
        gapsIn = 4;
        gapsOut = 8;
      };
    };
  };

  toJSON = name: value: pkgs.writeText name (builtins.toJSON value);
  riceFile = toJSON "estate-rice.json" rice;

  # Applies the rice, then the theme. Order matters: a rice with no theme
  # section clears the selected scheme, so the theme goes last. Runs only when
  # the inputs changed, so Hub tweaks between rebuilds survive a re-login.
  applyEstate = pkgs.writeShellScript "estate-look-apply" ''
    set -eu
    state="''${XDG_STATE_HOME:-$HOME/.local/state}/estate-look"
    stamp="${riceFile}:${builtins.hashString "sha256" (builtins.toJSON scheme)}"
    if [ -f "$state" ] && [ "$(cat "$state")" = "$stamp" ]; then
      exit 0
    fi
    PATH=/run/current-system/sw/bin:$PATH
    # Ryoku owns ~/.config/ryoku (its module refuses Home Manager files there),
    # so the rice is installed the way the Hub installs one: copied in, then applied.
    install -D -m 0644 ${riceFile} "''${XDG_CONFIG_HOME:-$HOME/.config}/ryoku/rices/estate/rice.json"
    ryoku-hub rice apply estate
    ryoku-shell theme estate
    mkdir -p "$(dirname "$state")"
    printf '%s' "$stamp" > "$state"
  '';
in
{
  # Ryoku reads user themes from ~/.local/share/ryoku/themes/<id>/.
  xdg.dataFile."ryoku/themes/estate/scheme.json".text = builtins.toJSON scheme;
  xdg.dataFile."ryoku/themes/estate/meta.json".text = builtins.toJSON meta;

  # Ryoku's SDDM helper refuses a skin whose real path leaves
  # ~/.local/share/qylock/themes, so a Nix-store symlink won't do: the skin is
  # copied in as real files on each switch.
  home.activation.estateLockSkin = lib.mkIf hasLockSkin (
    lib.hm.dag.entryAfter [ "writeBoundary" ] ''
      dest="${config.xdg.dataHome}/qylock/themes/estate"
      run mkdir -p "$dest"
      run ${pkgs.rsync}/bin/rsync -a --delete --chmod=u+w ${../estate/lockscreen/estate}/ "$dest"/
    ''
  );

  systemd.user.services.estate-look = {
    Unit = {
      Description = "Apply the Estate rice and theme to Ryoku";
      After = [ "ryoku-shell.service" ];
      Requires = [ "ryoku-shell.service" ];
      PartOf = [ "graphical-session.target" ];
    };
    Service = {
      Type = "oneshot";
      ExecStart = "${applyEstate}";
    };
    Install.WantedBy = [ "graphical-session.target" ];
  };
}
