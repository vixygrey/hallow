# Languages, linters, formatters and git tools. Project toolchains still
# belong in each repo's own dev shell, which direnv loads on the dev machines.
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
    # These go in the system gitconfig, so your own ~/.gitconfig stays yours,
    # `git config --global` still writes, and any setting there wins. Your
    # name, email and signing key belong there, never here.
    programs.git = {
      enable = true;
      config = {
        # Delta does nothing until git uses it: make it git's pager and its
        # diff filter for interactive staging.
        core.pager = "delta";
        interactive.diffFilter = "delta --color-only";

        init.defaultBranch = "main";
        # Rebase, never merge, when pulling, and fold fixup! commits in
        # automatically, with any uncommitted work set aside and put back.
        pull.rebase = true;
        rebase = {
          autoSquash = true;
          autoStash = true;
          updateRefs = true;
        };
        # The first push of a new branch sets its upstream.
        push.autoSetupRemote = true;
        # Branches deleted on the remote go from here on the next fetch.
        fetch.prune = true;
        # Remember how a conflict was resolved, and reuse it when it returns.
        rerere.enabled = true;
        # Conflicts show the common ancestor too, and diffs line up moved
        # code better.
        merge.conflictStyle = "zdiff3";
        diff.algorithm = "histogram";
      };
    };

    # ungoogled-chromium is for testing what Chrome users see; Zen stays the
    # default browser. These policies stop Chromium asking to take that over.
    programs.chromium = {
      enable = true;
      extraOpts.DefaultBrowserSettingEnabled = false;
    };

    # Inside, config is Home Manager's.
    home-manager.users.${user} =
      { config, ... }:
      {
        # The tools projects scaffolded by Quickening use, for editors and ad hoc
        # runs. Each project's own checks run the exact versions its package.json
        # or rust-toolchain.toml pins, so these never stand in for them. rustup
        # installs whichever Rust a project's rust-toolchain.toml names, and mise
        # (home/common.nix) whichever Node and pnpm its mise.toml names.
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
          serpl
          biome
          bacon
          posting
          d2
          mermaid-cli
          gitlogue
          yq-go
          delta
          gh
          typescript
          rustup
          ungoogled-chromium
          # Runs a command, such as an untrusted build, where it sees only the
          # project and what it needs (the sandbox decision): `sandbox pnpm install`.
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
          # pnpm and uv wait 7 days before installing a new package version, and
          # neither runs a package's own code at install time (#286).
          "pnpm/config.yaml".source = ../../dotfiles/.config/pnpm/config.yaml;
          "uv/uv.toml".source = ../../dotfiles/.config/uv/uv.toml;
        };
      };
  };
}
