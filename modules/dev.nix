# The dev workstation's extras. Project toolchains live in each repo's own
# dev shell (flake.nix + .envrc), which direnv loads when you cd in.
{ pkgs, user, ... }:
{
  # No gh: #186 drops it. Ryoku's own base set still installs it, and
  # removing it from there would mean patching Ryoku.
  environment.systemPackages = with pkgs; [
    just
    hyperfine
    tokei
  ];

  home-manager.users.${user} = {
    programs.direnv = {
      enable = true;
      nix-direnv.enable = true;
    };
  };
}
