# Zen, from the community Zen flake (Zen isn't in nixpkgs), dressed in Estate.
# Its stylesheets are generated from theme/palette.json, through
# estate/palette.nix, the way the flake's own Catppuccin preset themes Zen.
{ inputs, ... }:
let
  p = import ../estate/palette.nix;

  # Firefox's container colours, drawn from Estate's nearest hues.
  containers = {
    blue = p.lilac;
    turquoise = p.cyan;
    green = p.mint;
    yellow = p.yellow;
    orange = p.peach;
    red = p.red;
    pink = p.blush;
    purple = p.rose;
  };
  containerCss = builtins.concatStringsSep "\n" (
    builtins.attrValues (
      builtins.mapAttrs (name: colour: ''
        .identity-color-${name} {
          --identity-tab-color: ${colour} !important;
          --identity-icon-color: ${colour} !important;
        }
      '') containers
    )
  );

  # Zen's window: its sidebar, toolbars, panels and URL bar. Both stylesheets
  # apply only in dark mode, which the settings below select.
  userChrome = ''
    @media (prefers-color-scheme: dark) {
      :root {
        --zen-primary-color: ${p.lilac} !important;
        --zen-colors-primary: ${p.current} !important;
        --zen-colors-secondary: ${p.current} !important;
        --zen-colors-tertiary: ${p.panel_soft} !important;
        --zen-colors-border: ${p.selection} !important;
        --zen-themed-toolbar-bg: ${p.bg} !important;
        --zen-main-browser-background: ${p.bg} !important;
        --toolbox-bgcolor-inactive: ${p.bg} !important;
        --toolbar-bgcolor: ${p.current} !important;
        --toolbarbutton-icon-fill: ${p.lilac} !important;
        --toolbar-color: ${p.fg} !important;
        --toolbar-field-color: ${p.fg} !important;
        --toolbar-field-focus-color: ${p.fg} !important;
        --lwt-text-color: ${p.fg} !important;
        --tab-selected-textcolor: ${p.fg} !important;
        --arrowpanel-color: ${p.fg} !important;
        --arrowpanel-background: ${p.panel} !important;
        --sidebar-text-color: ${p.fg} !important;
        --lwt-sidebar-text-color: ${p.fg} !important;
        --lwt-sidebar-background-color: ${p.bg} !important;
        --newtab-text-primary-color: ${p.fg} !important;
        --newtab-background-color: ${p.bg} !important;
      }

      #TabsToolbar,
      hbox#titlebar,
      #zen-appcontent-navbar-container {
        background-color: ${p.bg} !important;
      }

      #zen-workspaces-button,
      .sidebar-placesTree,
      .urlbar-background {
        background-color: ${p.panel} !important;
      }

      .urlbarView-url {
        color: ${p.lilac} !important;
      }

      ${containerCss}
    }
  '';

  # Zen's own pages: about: pages, the new tab page and its settings.
  userContent = ''
    @media (prefers-color-scheme: dark) {
      @-moz-document url-prefix("about:") {
        :root {
          --in-content-page-color: ${p.fg} !important;
          --in-content-page-background: ${p.bg} !important;
          --color-accent-primary: ${p.lilac} !important;
          --color-accent-primary-hover: ${p.blush} !important;
          --color-accent-primary-active: ${p.rose} !important;
          background-color: ${p.bg} !important;
        }
      }

      @-moz-document url("about:newtab"), url("about:home") {
        :root {
          --newtab-background-color: ${p.bg} !important;
          --newtab-background-color-secondary: ${p.panel} !important;
          --newtab-element-hover-color: ${p.current} !important;
          --newtab-text-primary-color: ${p.fg} !important;
          --newtab-wordmark-color: ${p.fg} !important;
          --newtab-primary-action-background: ${p.lilac} !important;
        }
      }

      @-moz-document url-prefix("about:preferences") {
        :root {
          --zen-primary-color: ${p.lilac} !important;
          --zen-colors-primary: ${p.current} !important;
          --zen-colors-tertiary: ${p.panel_soft} !important;
          --in-content-text-color: ${p.fg} !important;
          --in-content-box-background: ${p.panel} !important;
          --link-color: ${p.lilac} !important;
          --link-color-hover: ${p.blush} !important;
        }

        .main-content {
          background-color: ${p.bg} !important;
        }

        groupbox,
        moz-card {
          background: ${p.panel} !important;
        }

        ${containerCss}
      }
    }
  '';
in
{
  imports = [ inputs.zen-browser.homeModules.beta ];

  programs.zen-browser = {
    enable = true;
    setAsDefaultBrowser = true;

    policies = {
      DisableTelemetry = true;
      DisableAppUpdate = true; # Nix updates Zen
    };

    # Declaring the profile makes Home Manager write Zen's profiles.ini, so on
    # a fresh install Zen creates this profile on its first start. A
    # non-empty userChrome also turns on
    # toolkit.legacyUserProfileCustomizations.stylesheets, which Zen needs to
    # read both stylesheets.
    profiles.default = {
      isDefault = true;
      inherit userChrome userContent;
      settings = {
        # The stylesheets apply under prefers-color-scheme: dark. Zen's own
        # dark mode (zen.view.window.scheme, 0 for dark) doesn't change that
        # media query, so the browser-wide setting is dark too.
        "ui.systemUsesDarkTheme" = 1;
        "zen.view.window.scheme" = 0;
      };
    };
  };
}
