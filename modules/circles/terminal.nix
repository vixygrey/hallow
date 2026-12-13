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
        zellij
        aria2
        duf
        harlequin
        aerc
        calcurse
        ncdu
        lnav
        nerdlog
        jless
      ];

      # Accounts and sync stay yours: `atuin register` or `atuin login`.
      programs.atuin.enable = true;

      # LS_COLORS, for ls, eza, fd and the rest, from vivid's Estate theme.
      xdg.configFile."vivid/themes/estate.yml".source = ../../dotfiles/.config/vivid/themes/estate.yml;
      programs.zsh.initContent = ''
        if (( $+commands[vivid] )) && [[ -z "$LS_COLORS" ]]; then
          export LS_COLORS="$(vivid generate estate)"
        fi
      '';
    };
  };
}
