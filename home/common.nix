# Your shell, your terminal, and the Estate sigils for the tools every host has.
#
# How each sigil reaches a file Ryoku also manages is set by ADR-0006:
# - Ryoku lays its own yazi.toml and btop.conf at every login, then lays
#   ~/.config/ryoku/user_edits/ over them. It skips symlinks there, so Hallow's
#   versions are copied in as regular files on each switch (below). Yazi's
#   theme.toml goes the same way; Ryoku's palette engine would overwrite it,
#   so estate-look turns Yazi off there (home/estate-ryoku.nix).
# - Fastfetch and Starship are seeded once and then yours, so they go through
#   the Estate rice and an Estate Starship layout (home/estate-ryoku.nix).
# Files Ryoku never ships (kitty/user.conf, btop/themes/estate.theme) go
# straight in.
{
  config,
  lib,
  pkgs,
  ...
}:
let
  # Hallow's versions of files Ryoku lays from user_edits at every login, by
  # their path under ~/.config. Each is copied to the same path under user_edits.
  userEdits = {
    "yazi/yazi.toml" = ../dotfiles/.config/yazi/yazi.toml;
    "yazi/theme.toml" = ../dotfiles/.config/yazi/theme.toml;
    "btop/btop.conf" = ../dotfiles/.config/btop/btop.conf;
  };
  userEditsDir = "${config.xdg.configHome}/ryoku/user_edits";
  # What the last switch copied, so the next one can remove a file Hallow no
  # longer ships instead of leaving it to override Ryoku forever.
  userEditsList = "${config.xdg.stateHome}/hallow/user-edits";
  userEditsManifest = pkgs.writeText "hallow-user-edits" (
    lib.concatLines (builtins.attrNames userEdits)
  );
in
{
  imports = [ ./zen.nix ];

  home.stateVersion = "26.11";

  # What Hallow left to Ryoku on CachyOS. Ryoku on NixOS installs bat, eza,
  # fzf, zoxide, Starship, yazi, fastfetch and mise through its optional apps.
  home.packages = with pkgs; [
    ripgrep
    fd
    jq
    btop
  ];

  home.sessionVariables = {
    EDITOR = "hx";
    VISUAL = "hx";
  };

  xdg.configFile = {
    # Ryoku's kitty.conf includes user.conf last, for your overrides.
    "kitty/user.conf".source = ../dotfiles/.config/kitty/user.conf;

    "btop/themes/estate.theme".source = ../dotfiles/.config/btop/themes/estate.theme;

    # Helix is your editor; the package is in the system set, for sudoedit too.
    "helix/config.toml".source = ../dotfiles/.config/helix/config.toml;
    "helix/themes/estate.toml".source = ../dotfiles/.config/helix/themes/estate.toml;
  };

  # Copies userEdits into Ryoku's overlay as regular files, after Home Manager
  # has removed its own old links there. Ryoku lays them at the next login, or
  # right away with `systemctl --user restart ryoku-materialize`.
  home.activation.hallowUserEdits = lib.hm.dag.entryAfter [ "linkGeneration" ] ''
    if [ -f ${lib.escapeShellArg userEditsList} ]; then
      while IFS= read -r rel; do
        [ -n "$rel" ] || continue
        if ! ${pkgs.gnugrep}/bin/grep -qxF -- "$rel" ${userEditsManifest}; then
          run rm -f $VERBOSE_ARG -- ${lib.escapeShellArg userEditsDir}/"$rel"
        fi
      done < ${lib.escapeShellArg userEditsList}
    fi
    ${lib.concatStrings (
      lib.mapAttrsToList (rel: src: ''
        run rm -f $VERBOSE_ARG -- ${lib.escapeShellArg "${userEditsDir}/${rel}"}
        run install -D -m 0644 $VERBOSE_ARG ${src} ${lib.escapeShellArg "${userEditsDir}/${rel}"}
      '') userEdits
    )}
    run install -D -m 0644 $VERBOSE_ARG ${userEditsManifest} ${lib.escapeShellArg userEditsList}
  '';

  # A reference to keep at hand while Helix becomes muscle memory.
  home.file."Desktop/helix-guide.md".source = ../docs/helix-guide.md;

  # Ryoku's /etc/zshrc already starts Starship, zoxide, fzf, mise and
  # fastfetch, so Home Manager doesn't start them again.
  programs.zsh = {
    enable = true;
    autosuggestion.enable = true;
    syntaxHighlighting.enable = true;
    initContent = ''
      # Ryoku's /etc/zshrc sets EDITOR to nvim before this file runs.
      export EDITOR=hx VISUAL=hx

      # Coding agents get plain commands, not your aliases.
      if [[ -z "''${AI_AGENT:-}" ]]; then
        (( $+commands[bat] )) && alias cat='bat --paging=never'
        if (( $+commands[eza] )); then
          alias ls='eza --icons'
          alias ll='eza -la --icons --git'
          alias la='eza -a --icons'
          alias lt='eza --tree --icons --level=3'
        fi
        (( $+commands[btop] )) && alias top='btop'
        (( $+commands[aria2c] )) && alias dl='aria2c'
        (( $+commands[yazi] )) && alias y='yazi'
        (( $+commands[doggo] )) && alias dig='doggo'
        (( $+commands[duf] )) && alias df='duf'
      fi

      # Anything you haven't declared yet. Not managed by Home Manager.
      [[ -r "$HOME/.zshrc.local" ]] && source "$HOME/.zshrc.local"
    '';
  };

  # bat isn't one of Ryoku's matugen targets, so it gets Hallow's Estate theme.
  programs.bat = {
    enable = true;
    themes.Estate = {
      src = ../dotfiles/.config/bat/themes;
      file = "Estate.tmTheme";
    };
    config = {
      theme = "Estate";
      style = "numbers,changes,header,grid";
      italic-text = "always";
    };
  };
}
