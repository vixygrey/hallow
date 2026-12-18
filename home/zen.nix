# Zen, from the community Zen flake (Zen isn't in nixpkgs).
{ inputs, ... }:
{
  imports = [ inputs.zen-browser.homeModules.beta ];

  programs.zen-browser = {
    enable = true;
    setAsDefaultBrowser = true;

    policies = {
      DisableTelemetry = true;
      DisableAppUpdate = true; # Nix updates Zen
    };
  };
}
