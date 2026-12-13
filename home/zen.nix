# Zen, from the community Zen flake (Zen isn't in nixpkgs, and Ryoku's own
# browser option only offers Chromium or Firefox).
{ inputs, pkgs, ... }:
let
  # Ryoku's palette bridge ships a Mozilla-signed Zen extension that makes Zen
  # follow Ryoku's palette, which is Estate here. The version is in the file
  # name; if a Ryoku update bumps it, update it here too.
  paletteBridge = inputs.ryoku.packages.${pkgs.stdenv.hostPlatform.system}.ryoku-palette-bridge;
  paletteXpi = "${paletteBridge}/share/ryoku/palette-bridge/zen-extension/ryoku-zen-palette-1.0.3.xpi";
in
{
  imports = [ inputs.zen-browser.homeModules.beta ];

  programs.zen-browser = {
    enable = true;
    setAsDefaultBrowser = true;

    policies = {
      DisableTelemetry = true;
      DisableAppUpdate = true; # Nix updates Zen
      ExtensionSettings = {
        "ryoku-zen-palette@local" = {
          install_url = "file://${paletteXpi}";
          installation_mode = "force_installed";
        };
      };
    };
  };
}
