# Languages, linters, formatters and git tools. Project toolchains still
# belong in each repo's own dev shell, which direnv loads on the dev host.
{
  config,
  lib,
  pkgs,
  user,
  ...
}:
{
  options.hallow.circles.developer.enable = lib.mkEnableOption "the developer circle";

  config = lib.mkIf config.hallow.circles.developer.enable {
    # Delta does nothing until git uses it: make it git's pager and its diff
    # filter for interactive staging. These go in the system gitconfig, so your
    # own ~/.gitconfig stays yours and `git config --global` still writes.
    programs.git = {
      enable = true;
      config = {
        core.pager = "delta";
        interactive.diffFilter = "delta --color-only";
      };
    };

    home-manager.users.${user} =
      { config, ... }:
      {
        home.packages = with pkgs; [
          uv
          xh
          mkcert
          pnpm
          prettier
          ruff
          shellcheck
          shfmt
          pre-commit
          ast-grep
          posting
          d2
          gitlogue
          yq-go
          lazygit
          delta
          typescript
          jujutsu
          (callPackage ../../pkgs/croft.nix { })
        ];

        # Tools you install yourself with `uv tool` or `pnpm add -g` land in
        # stable places of your own, on PATH.
        home.sessionVariables = {
          PNPM_HOME = "${config.xdg.dataHome}/pnpm";
          UV_TOOL_BIN_DIR = "${config.home.homeDirectory}/.local/bin";
        };
        home.sessionPath = [
          "${config.home.homeDirectory}/.local/bin"
          "${config.xdg.dataHome}/pnpm"
        ];

        # Ryoku doesn't theme lazygit, so it wears Hallow's Estate sigil.
        xdg.configFile."lazygit/config.yml".source = ../../dotfiles/.config/lazygit/config.yml;

        # Jujutsu sits beside git, never in place of it. Its Estate colours go
        # in conf.d, so ~/.config/jj/config.toml stays yours to write.
        xdg.configFile."jj/conf.d/estate.toml".source = ../../dotfiles/.config/jj/conf.d/estate.toml;
      };
  };
}
