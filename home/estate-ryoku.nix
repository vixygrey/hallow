# Estate inside Ryoku, declared:
# - the Estate colour theme, as a Ryoku user theme (Noctalia-format scheme.json),
#   which matugen fans out to every app Ryoku themes;
# - the Estate rice: fonts, Hyprland window look, the lock screen choice, and
#   Hallow's Fastfetch readout;
# - Hallow's Starship prompt, as a Starship layout named estate;
# - Yazi taken off Ryoku's per-app palette rendering, so Hallow's yazi theme
#   isn't overwritten;
# - an optional Estate lock screen skin, installed as real files;
# - a login service that applies all of these whenever any of them changes.
# Fastfetch and Starship go this way because Ryoku seeds their configs once and
# then treats them as yours, editable in the Hub (ADR-0006).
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
  # one stays small: colour mode, fonts, window look, touchpad input, lock
  # screen, and the Fastfetch readout. Bar style, widget layout and the dock
  # stay whatever you pick in the Hub.
  hasLockSkin = builtins.pathExists ../estate/lockscreen/estate/Main.qml;
  # Applying the rice copies this into ~/.config/fastfetch/config.jsonc.
  fastfetchStyle = ../dotfiles/.config/fastfetch/config.jsonc;
  # Ryoku's Hub reads Starship layouts from ~/.config/starship/layouts/ and
  # writes the selected one to ~/.config/starship.toml.
  starshipLayout = ../dotfiles/.config/starship.toml;
  # Ryoku's palette engine (matugen) writes ~/.config/yazi/theme.toml on every
  # render, over the copy of Hallow's theme that Ryoku lays from user_edits.
  # Turning Yazi off in Ryoku's per-app roster leaves Hallow's theme in place.
  # `ryoku-hub matugen set` merges into the stored roster, so the other apps
  # keep whatever you chose in the Hub.
  matugenSettings = {
    templates = {
      yazi = false;
    };
  };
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
    assets = {
      fastfetchStyle = "fastfetch.jsonc";
    }
    // lib.optionalAttrs hasLockSkin { lock = "estate"; };
    look = {
      shell = {
        fontFamily = "Linux Libertine";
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
    # Input is a behavior layer, not part of look: a rice carries it under
    # top-level layers, and `ryoku-hub rice apply` applies layers only when
    # named, so estate-look passes "input" below. The layer merges over the
    # live hypr.json input section, so keys not named here keep Hub choices.
    # Touchpad-only keys, rendered as Hyprland's touchpad = { ... } block;
    # hosts without a touchpad ignore them. Keyboard keys stay yours.
    layers.input = {
      naturalScroll = false;
      tapToClick = false;
      tapAndDrag = false;
      clickfinger = true;
      middleEmulation = false;
      disableWhileTyping = true;
      touchScrollFactor = 1;
    };
  };

  toJSON = name: value: pkgs.writeText name (builtins.toJSON value);
  riceFile = toJSON "estate-rice.json" rice;

  # Applies the palette-engine settings, the rice, the Starship layout, then the
  # theme. Order matters: a
  # rice with no theme section clears the selected scheme, so the theme goes
  # last. Runs only when the inputs changed, so Hub tweaks between rebuilds
  # survive a re-login.
  applyEstate = pkgs.writeShellScript "estate-look-apply" ''
    set -eu
    state="''${XDG_STATE_HOME:-$HOME/.local/state}/estate-look"
    stamp="${riceFile}:${fastfetchStyle}:${starshipLayout}:${builtins.hashString "sha256" (builtins.toJSON matugenSettings)}:${builtins.hashString "sha256" (builtins.toJSON scheme)}"
    if [ -f "$state" ] && [ "$(cat "$state")" = "$stamp" ]; then
      exit 0
    fi
    PATH=/run/current-system/sw/bin:$PATH
    config_home="''${XDG_CONFIG_HOME:-$HOME/.config}"
    # Ryoku owns ~/.config/ryoku (its module refuses Home Manager files there),
    # so the rice is installed the way the Hub installs one: copied in, then applied.
    # Before anything renders the palette, so no render in this run touches
    # Hallow's yazi theme.
    ryoku-hub matugen set ${lib.escapeShellArg (builtins.toJSON matugenSettings)}
    install -D -m 0644 ${riceFile} "$config_home/ryoku/rices/estate/rice.json"
    install -D -m 0644 ${fastfetchStyle} "$config_home/ryoku/rices/estate/fastfetch.jsonc"
    # "input" also applies the rice's input layer over the live one; a bare
    # apply would leave it out.
    ryoku-hub rice apply estate input
    # Applying a rice ignores a failed copy of its Fastfetch config, so check it.
    if ! ${pkgs.diffutils}/bin/cmp -s ${fastfetchStyle} "$config_home/fastfetch/config.jsonc"; then
      echo "ERROR: the Estate rice did not install Hallow's Fastfetch config at $config_home/fastfetch/config.jsonc" >&2
      exit 1
    fi
    # The fixed palette shows the readout and prompt in Hallow's own colours;
    # the wallpaper palette would re-tint them.
    ryoku-hub fastfetch palette fixed
    # Select the layout before the palette: with no layout selected, the Hub
    # falls back to its default, pill, which Ryoku on NixOS doesn't install.
    ryoku-hub starship set estate
    ryoku-hub starship palette fixed
    ryoku-shell theme estate
    mkdir -p "$(dirname "$state")"
    printf '%s' "$stamp" > "$state"
  '';
in
{
  # A layout file Ryoku doesn't ship, so Ryoku's materializer leaves it alone;
  # estate-look selects it.
  xdg.configFile."starship/layouts/estate.toml".source = starshipLayout;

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
      Description = "Apply the Estate rice, prompt and theme to Ryoku";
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
