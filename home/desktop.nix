# The desktop, as your account sees it (the desktop decision): Hyprland's config, Noctalia's
# settings and the Estate palette it uses, and GTK, Qt and the cursor. Every
# colour comes from theme/palette.json, through estate/palette.nix.
{ lib, pkgs, ... }:
let
  p = import ../estate/palette.nix;
  hex = lib.removePrefix "#";
  # Hyprland's colour syntax.
  rgb = c: "rgb(${hex c})";
  rgba = c: alpha: "rgba(${hex c}${alpha})";
  cursor = "Bibata-Modern-Ice";
in
{
  # Hyprland, from Hyprland 0.57's example config with Noctalia's recommended
  # settings for Hyprland added. Hallow changes a default only where a comment
  # says why. NixOS's programs.hyprland installs Hyprland and its portal, so
  # Home Manager only writes ~/.config/hypr/hyprland.lua. Its systemd
  # integration starts graphical-session.target, which starts Noctalia.
  wayland.windowManager.hyprland = {
    enable = true;
    package = null;
    portalPackage = null;
    configType = "lua";
    extraConfig = ''
      hl.monitor({
          output   = "",
          mode     = "preferred",
          position = "auto",
          scale    = "auto",
      })

      local terminal    = "kitty"
      local fileManager = "nautilus"
      local mainMod     = "SUPER"
      -- Noctalia's IPC: its launcher, control center and on-screen indicators.
      local ipc         = "noctalia msg "

      hl.env("XCURSOR_THEME", "${cursor}")
      hl.env("XCURSOR_SIZE", "24")
      hl.env("HYPRCURSOR_SIZE", "24")

      hl.config({
          general = {
              -- Estate's window look: smaller gaps and corners than the
              -- example, and borders in Estate's colours.
              gaps_in  = 4,
              gaps_out = 8,

              border_size = 2,

              col = {
                  active_border   = "${rgb p.rose}",
                  inactive_border = "${rgb p.current}",
              },

              resize_on_border = false,
              allow_tearing = false,
              layout = "dwindle",
          },

          decoration = {
              rounding       = 6,
              rounding_power = 2,

              active_opacity   = 1.0,
              inactive_opacity = 1.0,

              shadow = {
                  enabled      = true,
                  range        = 4,
                  render_power = 3,
                  color        = "${rgba p.black "ee"}",
              },

              -- Noctalia's recommended blur, which its bar and panels use.
              blur = {
                  enabled  = true,
                  xray     = true,
                  size     = 3,
                  passes   = 2,
                  vibrancy = 0.1696,
              },
          },

          animations = {
              enabled = true,
          },
      })

      hl.curve("easeOutQuint",   { type = "bezier", points = { {0.23, 1},    {0.32, 1}    } })
      hl.curve("easeInOutCubic", { type = "bezier", points = { {0.65, 0.05}, {0.36, 1}    } })
      hl.curve("linear",         { type = "bezier", points = { {0, 0},       {1, 1}       } })
      hl.curve("almostLinear",   { type = "bezier", points = { {0.5, 0.5},   {0.75, 1}    } })
      hl.curve("quick",          { type = "bezier", points = { {0.15, 0},    {0.1, 1}     } })
      hl.curve("easy",           { type = "spring", mass = 1, stiffness = 238.1191, damping = 24.21279333 })

      hl.animation({ leaf = "global",        enabled = true,  speed = 10,   bezier = "default" })
      hl.animation({ leaf = "border",        enabled = true,  speed = 5.39, bezier = "easeOutQuint" })
      hl.animation({ leaf = "windows",       enabled = true,  speed = 4.79, spring = "easy" })
      hl.animation({ leaf = "windowsIn",     enabled = true,  speed = 4.1,  spring = "easy",         style = "popin 87%" })
      hl.animation({ leaf = "windowsOut",    enabled = true,  speed = 1.49, bezier = "linear",       style = "popin 87%" })
      hl.animation({ leaf = "fadeIn",        enabled = true,  speed = 1.73, bezier = "almostLinear" })
      hl.animation({ leaf = "fadeOut",       enabled = true,  speed = 1.46, bezier = "almostLinear" })
      hl.animation({ leaf = "fade",          enabled = true,  speed = 3.03, bezier = "quick" })
      hl.animation({ leaf = "layers",        enabled = true,  speed = 3.81, bezier = "easeOutQuint" })
      hl.animation({ leaf = "layersIn",      enabled = true,  speed = 4,    bezier = "easeOutQuint", style = "fade" })
      hl.animation({ leaf = "layersOut",     enabled = true,  speed = 1.5,  bezier = "linear",       style = "fade" })
      hl.animation({ leaf = "fadeLayersIn",  enabled = true,  speed = 1.79, bezier = "almostLinear" })
      hl.animation({ leaf = "fadeLayersOut", enabled = true,  speed = 1.39, bezier = "almostLinear" })
      hl.animation({ leaf = "workspaces",    enabled = true,  speed = 1.94, bezier = "almostLinear", style = "fade" })
      hl.animation({ leaf = "workspacesIn",  enabled = true,  speed = 1.21, bezier = "almostLinear", style = "fade" })
      hl.animation({ leaf = "workspacesOut", enabled = true,  speed = 1.94, bezier = "almostLinear", style = "fade" })
      hl.animation({ leaf = "zoomFactor",    enabled = true,  speed = 7,    bezier = "quick" })

      hl.config({
          dwindle = {
              preserve_split = true,
          },
          master = {
              new_status = "master",
          },
          scrolling = {
              fullscreen_on_one_column = true,
          },
          misc = {
              force_default_wallpaper = -1,
              disable_hyprland_logo   = false,
          },
          layers = {
              allow_new_top_layers_over_existing_fullscreen = true,
          },
      })

      hl.config({
          input = {
              kb_layout  = "us",
              kb_variant = "",
              kb_model   = "",
              kb_options = "",
              kb_rules   = "",

              follow_mouse = 1,

              sensitivity = 0,

              -- Estate's touchpad: click with the pad, not by tapping, with two
              -- fingers for a right click, and ignore the pad while typing.
              touchpad = {
                  natural_scroll          = false,
                  tap_to_click            = false,
                  tap_and_drag            = false,
                  clickfinger_behavior    = true,
                  middle_button_emulation = false,
                  disable_while_typing    = true,
                  scroll_factor           = 1.0,
              },
          },
      })

      hl.gesture({
          fingers = 3,
          direction = "horizontal",
          action = "workspace"
      })

      hl.bind(mainMod .. " + Q", hl.dsp.exec_cmd(terminal))
      hl.bind(mainMod .. " + C", hl.dsp.window.close())
      hl.bind(mainMod .. " + M", hl.dsp.exec_cmd("command -v hyprshutdown >/dev/null 2>&1 && hyprshutdown || hyprctl dispatch 'hl.dsp.exit()'"))
      hl.bind(mainMod .. " + E", hl.dsp.exec_cmd(fileManager))
      hl.bind(mainMod .. " + V", hl.dsp.window.float({ action = "toggle" }))
      hl.bind(mainMod .. " + P", hl.dsp.window.pseudo())
      hl.bind(mainMod .. " + J", hl.dsp.layout("togglesplit"))

      -- Noctalia's binds. Its launcher replaces the example's Super+R, which
      -- opens a launcher Hallow doesn't install.
      hl.bind(mainMod .. " + Space", hl.dsp.exec_cmd(ipc .. "panel-toggle launcher"))
      hl.bind(mainMod .. " + S", hl.dsp.exec_cmd(ipc .. "panel-toggle control-center"))
      hl.bind(mainMod .. " + comma", hl.dsp.exec_cmd(ipc .. "settings-toggle"))
      hl.bind("ALT + Tab", hl.dsp.exec_cmd(ipc .. "window-switcher hold"))
      hl.bind("ALT + SHIFT + Tab", hl.dsp.exec_cmd(ipc .. "window-switcher hold reverse"))

      hl.bind(mainMod .. " + left",  hl.dsp.focus({ direction = "left" }))
      hl.bind(mainMod .. " + right", hl.dsp.focus({ direction = "right" }))
      hl.bind(mainMod .. " + up",    hl.dsp.focus({ direction = "up" }))
      hl.bind(mainMod .. " + down",  hl.dsp.focus({ direction = "down" }))

      for i = 1, 10 do
          local key = i % 10
          hl.bind(mainMod .. " + " .. key,             hl.dsp.focus({ workspace = i }))
          hl.bind(mainMod .. " + SHIFT + " .. key,     hl.dsp.window.move({ workspace = i }))
      end

      -- The example's scratchpad, moved off Super+S, which opens Noctalia's
      -- control center: Super+Shift+S shows it, Super+Ctrl+S moves a window there.
      hl.bind(mainMod .. " + SHIFT + S", hl.dsp.workspace.toggle_special("magic"))
      hl.bind(mainMod .. " + CTRL + S",  hl.dsp.window.move({ workspace = "special:magic" }))

      hl.bind(mainMod .. " + mouse_down", hl.dsp.focus({ workspace = "e+1" }))
      hl.bind(mainMod .. " + mouse_up",   hl.dsp.focus({ workspace = "e-1" }))

      hl.bind(mainMod .. " + mouse:272", hl.dsp.window.drag(),   { mouse = true })
      hl.bind(mainMod .. " + mouse:273", hl.dsp.window.resize(), { mouse = true })

      -- Volume and brightness through Noctalia, which shows its on-screen
      -- indicator for each change.
      hl.bind("XF86AudioRaiseVolume", hl.dsp.exec_cmd(ipc .. "volume-up"),       { locked = true, repeating = true })
      hl.bind("XF86AudioLowerVolume", hl.dsp.exec_cmd(ipc .. "volume-down"),     { locked = true, repeating = true })
      hl.bind("XF86AudioMute",        hl.dsp.exec_cmd(ipc .. "volume-mute"),     { locked = true, repeating = true })
      hl.bind("XF86AudioMicMute",     hl.dsp.exec_cmd("wpctl set-mute @DEFAULT_AUDIO_SOURCE@ toggle"), { locked = true, repeating = true })
      hl.bind("XF86MonBrightnessUp",  hl.dsp.exec_cmd(ipc .. "brightness-up"),   { locked = true, repeating = true })
      hl.bind("XF86MonBrightnessDown",hl.dsp.exec_cmd(ipc .. "brightness-down"), { locked = true, repeating = true })

      hl.bind("XF86AudioNext",  hl.dsp.exec_cmd("playerctl next"),       { locked = true })
      hl.bind("XF86AudioPause", hl.dsp.exec_cmd("playerctl play-pause"), { locked = true })
      hl.bind("XF86AudioPlay",  hl.dsp.exec_cmd("playerctl play-pause"), { locked = true })
      hl.bind("XF86AudioPrev",  hl.dsp.exec_cmd("playerctl previous"),   { locked = true })

      hl.window_rule({
          name  = "suppress-maximize-events",
          match = { class = ".*" },

          suppress_event = "maximize",
      })

      hl.window_rule({
          name  = "fix-xwayland-drags",
          match = {
              class      = "^$",
              title      = "^$",
              xwayland   = true,
              float      = true,
              fullscreen = false,
              pin        = false,
          },

          no_focus = true,
      })

      hl.window_rule({
          name  = "move-hyprland-run",
          match = { class = "hyprland-run" },

          move  = "20 monitor_h-120",
          float = true,
      })

      hl.window_rule({
          name  = "noctalia-settings",
          match = { class = "dev.noctalia.Noctalia" },

          float = true,
          size  = "monitor_w*0.5625 monitor_h*0.85",
      })

      -- Noctalia animates its own surfaces, and Hyprland's layer animations on
      -- top of them glitch, so they're off for Noctalia's layers.
      hl.layer_rule({
          name  = "noctalia-no-anim",
          match = {
              namespace = "^noctalia-(bar-.+|notification|dock|panel|attached-panel|osd|window-switcher)$",
          },
          no_anim = true,
      })

      hl.layer_rule({
          name  = "noctalia-blur",
          match = {
              namespace = "^noctalia-(bar-.+|notification|dock|panel|attached-panel|osd|window-switcher)$",
          },
          ignore_alpha = 0.5,
          blur         = true,
          blur_popups  = true,
      })
    '';
  };

  # Noctalia, started by systemd with the graphical session, and restarted when
  # its settings change. checkConfig, on by default, validates the settings at
  # build time, so a setting a Noctalia update renamed fails the switch, not
  # the desktop. Changes made in Noctalia's settings panel last until the next
  # switch replaces this file.
  programs.noctalia = {
    enable = true;
    systemd.enable = true;
    settings = {
      shell = {
        font_family = "Linux Libertine O";
        # Noctalia's polkit agent asks for your password when an app needs
        # an administrator, such as Nautilus mounting a drive. Nothing else
        # in the session provides one.
        polkit_agent = true;
      };
      theme = {
        mode = "dark";
        source = "custom";
        custom_palette = "Estate";
        # Home Manager writes every app's colours, so Noctalia's templates,
        # which write into those apps' files, stay off (the desktop decision).
        templates = {
          enable_builtin_templates = false;
          enable_community_templates = false;
        };
      };
      # Noctalia seeds these two disabled. Hallow turns them on, so an
      # unattended machine locks itself: nothing enters uninvited.
      idle.behavior = {
        lock = {
          timeout = 600;
          action = "lock";
          enabled = true;
        };
        screen-off = {
          timeout = 660;
          action = "screen_off";
          enabled = true;
        };
      };
    };

    # Estate, as a Noctalia palette (format 2): lilac for the primary accent,
    # blush and rose after it, surfaces from bg and panel, and the terminal
    # colours of Hallow's kitty sigil.
    customPalettes.Estate = {
      version = 2;
      base = "Estate";
      dark = {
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
        surface_container = p.panel;
        on_surface_variant = p.muted;
        outline_variant = p.selection;
        shadow = p.black;
        hover = p.current;
        on_hover = p.fg;
        terminal = {
          background = p.bg;
          foreground = p.fg;
          cursor = p.rose;
          cursor_text = p.bg;
          selection_bg = p.selection;
          selection_fg = p.fg;
          normal = {
            black = p.panel_soft;
            red = p.red;
            green = p.mint;
            yellow = p.yellow;
            blue = p.lilac;
            magenta = p.rose;
            cyan = p.cyan;
            white = p.fg;
          };
          bright = {
            black = p.comment;
            red = p.red;
            green = p.mint;
            yellow = p.yellow;
            blue = p.lilac;
            magenta = p.blush;
            cyan = p.cyan;
            white = p.white;
          };
        };
      };
    };
  };

  home.pointerCursor = {
    enable = true;
    package = pkgs.bibata-cursors;
    name = cursor;
    size = 24;
    gtk.enable = true;
  };

  # GTK apps in adw-gtk3's dark look, recoloured to Estate through the named
  # colours GTK 3 (adw-gtk3) and GTK 4 (libadwaita) both read.
  gtk =
    let
      estateCss = ''
        @define-color accent_color ${p.lilac};
        @define-color accent_bg_color ${p.lilac};
        @define-color accent_fg_color ${p.bg};
        @define-color destructive_color ${p.red};
        @define-color destructive_bg_color ${p.red};
        @define-color destructive_fg_color ${p.bg};
        @define-color error_color ${p.red};
        @define-color success_color ${p.mint};
        @define-color warning_color ${p.peach};
        @define-color window_bg_color ${p.bg};
        @define-color window_fg_color ${p.fg};
        @define-color view_bg_color ${p.panel_soft};
        @define-color view_fg_color ${p.fg};
        @define-color headerbar_bg_color ${p.panel};
        @define-color headerbar_fg_color ${p.fg};
        @define-color sidebar_bg_color ${p.panel_soft};
        @define-color sidebar_fg_color ${p.fg};
        @define-color card_bg_color ${p.panel};
        @define-color card_fg_color ${p.fg};
        @define-color dialog_bg_color ${p.panel};
        @define-color dialog_fg_color ${p.fg};
        @define-color popover_bg_color ${p.panel};
        @define-color popover_fg_color ${p.fg};
      '';
    in
    {
      enable = true;
      theme = {
        package = pkgs.adw-gtk3;
        name = "adw-gtk3-dark";
      };
      iconTheme = {
        package = pkgs.papirus-icon-theme;
        name = "Papirus-Dark";
      };
      font = {
        name = "Linux Libertine O";
        size = 11;
      };
      gtk3.extraCss = estateCss;
      gtk4.extraCss = estateCss;
    };

  # Dark mode for apps that ask the settings portal, such as libadwaita's.
  dconf.settings."org/gnome/desktop/interface".color-scheme = "prefer-dark";

  # Qt apps follow the GTK theme.
  qt = {
    enable = true;
    platformTheme.name = "gtk3";
  };
}
