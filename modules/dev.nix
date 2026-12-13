# The dev workstation's extras. Project toolchains live in each repo's own
# dev shell (flake.nix + .envrc), which direnv loads when you cd in.
{ pkgs, user, ... }:
{
  environment.systemPackages = with pkgs; [
    gh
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
