# The inner circle: terminal tools for everyday work.
{
  config,
  lib,
  pkgs,
  user,
  ...
}:
{
  options.hallow.circles.terminal.enable = lib.mkEnableOption "the terminal circle";

  config = lib.mkIf config.hallow.circles.terminal.enable {
    # Bandwhich reads traffic per process. This wrapper grants it exactly the
    # capabilities it needs, so it never runs as root.
    programs.bandwhich.enable = true;

    home-manager.users.${user} = {
      home.packages = with pkgs; [
        vivid
        ouch
        glow
        eilmeldung
        aria2
        duf
        harlequin
        aerc
        ncdu
        lnav
        nerdlog
        jless
        procs
        nix-tree
        nix-du
        systemctl-tui
        termscp
      ];

      # Accounts and sync stay yours: `atuin register` or `atuin login`.
      programs.atuin.enable = true;
      # Ctrl-R searches Atuin's history, not fzf's (home/common.nix).
      programs.fzf.historyWidget.command = "";

      # Atuin puts its own search first in zsh's inline suggestions, which then
      # offer the newest matching command from all your history, however long.
      # After Atuin starts, suggest what Tab would complete here (files in this
      # folder, for one), then this shell's history, skipping commands of 50
      # characters or more. Atuin's search stays on Ctrl+R and the Up arrow.
      programs.zsh.autosuggestion.strategy = [
        "completion"
        "history"
      ];

      # tldr pages, kept fresh: tealdeer downloads them on first use, then
      # again when they're more than a month old.
      programs.tealdeer = {
        enable = true;
        settings.updates.auto_update = true;
      };

      xdg.configFile = {
        # LS_COLORS, for ls, eza, fd and the rest, from vivid's Estate theme.
        "vivid/themes/estate.yml".source = ../../dotfiles/.config/vivid/themes/estate.yml;
      };
      programs.zsh.initContent = lib.mkMerge [
        # After Atuin's setup, which runs at the default order.
        (lib.mkOrder 1500 ''
          ZSH_AUTOSUGGEST_STRATEGY=(''${ZSH_AUTOSUGGEST_STRATEGY:#atuin})
          ZSH_AUTOSUGGEST_HISTORY_IGNORE='?(#c50,)'
        '')
        ''
          if (( $+commands[vivid] )) && [[ -z "$LS_COLORS" ]]; then
            export LS_COLORS="$(vivid generate estate)"
          fi
        ''
      ];
    };
  };
}
