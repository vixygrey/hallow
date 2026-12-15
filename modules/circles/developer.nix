# Languages, linters, formatters and git tools. Project toolchains still
# belong in each repo's own dev shell, which direnv loads on the dev machines.
{
  config,
  lib,
  pkgs,
  user,
  ...
}:
let
  # Selects Croft's Estate theme on a machine where Croft has no config yet.
  croftSeed = pkgs.writeText "croft-config.json" (builtins.toJSON { theme = "estate"; });
in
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

    # ungoogled-chromium is for testing what Chrome users see; Zen stays the
    # default browser. These policies stop Chromium asking to take that over.
    programs.chromium = {
      enable = true;
      extraOpts.DefaultBrowserSettingEnabled = false;
    };

    # Inside, config and lib are Home Manager's: lib.hm lives only there.
    home-manager.users.${user} =
      { config, lib, ... }:
      {
        # The tools projects scaffolded by Quickening use, for editors and ad hoc
        # runs. Each project's own checks run the exact versions its package.json
        # or rust-toolchain.toml pins, so these never stand in for them. rustup
        # installs whichever Rust a project's rust-toolchain.toml names, and mise
        # (from Ryoku) whichever Node and pnpm its mise.toml names.
        home.packages = with pkgs; [
          uv
          xh
          mkcert
          pnpm
          prettier
          eslint
          stylelint
          ruff
          shellcheck
          shfmt
          pre-commit
          gitleaks
          ast-grep
          posting
          d2
          mermaid-cli
          gitlogue
          yq-go
          lazygit
          delta
          typescript
          rustup
          jujutsu
          jjui
          ungoogled-chromium
          (callPackage ../../pkgs/croft.nix { })
          (callPackage ../../pkgs/jj-push.nix { })
          # Runs a command, such as an untrusted build, where it sees only the
          # project and what it needs (ADR-0010): `sandbox pnpm install`.
          (callPackage ../../pkgs/sandbox.nix { })
        ];

        # Tools you install yourself with `uv tool` or `pnpm add -g` land in
        # stable places of your own, on PATH.
        home.sessionVariables = {
          PNPM_HOME = "${config.xdg.dataHome}/pnpm";
          UV_TOOL_BIN_DIR = "${config.home.homeDirectory}/.local/bin";

          # npm waits 7 days before installing a new package version, and runs
          # no install scripts, for every project (#286). These are variables,
          # not ~/.npmrc, because `npm login` keeps your tokens in that file.
          # They outrank a project's .npmrc; for one deliberate exception, pass
          # --min-release-age=0 or --ignore-scripts=false on that command.
          NPM_CONFIG_MIN_RELEASE_AGE = "7";
          NPM_CONFIG_IGNORE_SCRIPTS = "true";
        };
        home.sessionPath = [
          "${config.home.homeDirectory}/.local/bin"
          "${config.xdg.dataHome}/pnpm"
        ];

        xdg.configFile = {
          # Ryoku doesn't theme lazygit, so it wears Hallow's Estate sigil.
          "lazygit/config.yml".source = ../../dotfiles/.config/lazygit/config.yml;

          # Jujutsu is the default, with git as the fallback. Its Estate colours,
          # signing on push, line endings, delta, and the `jj push` alias go in
          # conf.d, so ~/.config/jj/config.toml stays yours to write.
          "jj/conf.d/estate.toml".source = ../../dotfiles/.config/jj/conf.d/estate.toml;

          # jjui never writes its config.toml, so Home Manager can own it.
          "jjui/config.toml".source = ../../dotfiles/.config/jjui/config.toml;
          "jjui/themes/estate.toml".source = ../../dotfiles/.config/jjui/themes/estate.toml;

          # pnpm and uv wait 7 days before installing a new package version, and
          # neither runs a package's own code at install time (#286).
          "pnpm/config.yaml".source = ../../dotfiles/.config/pnpm/config.yaml;
          "uv/uv.toml".source = ../../dotfiles/.config/uv/uv.toml;

          # Croft's Estate theme, as a theme-only extension Croft loads at launch.
          "croft/extensions/theme-estate/extension.toml".source =
            ../../dotfiles/.config/croft/extensions/theme-estate/extension.toml;
        };

        # Croft's theme picker writes config.json, so Home Manager never owns
        # it. Estate is selected once, by seeding the file only if it doesn't
        # exist yet. After that the file, and the picker, are yours.
        home.activation.croftEstate = lib.hm.dag.entryAfter [ "writeBoundary" ] ''
          croft_config="${config.xdg.configHome}/croft/config.json"
          if [ ! -e "$croft_config" ] && [ ! -L "$croft_config" ]; then
            run mkdir -p "$(dirname "$croft_config")"
            run install -m 0600 ${croftSeed} "$croft_config"
          fi
        '';
      };
  };
}
