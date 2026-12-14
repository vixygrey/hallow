# Your shell, your terminal, and the Estate sigils for the tools every host has.
#
# Ryoku materializes its own configs into ~/.config at every login. For a file
# Ryoku ships there (starship.toml, fastfetch/config.jsonc, yazi/yazi.toml,
# btop/btop.conf), Hallow's version goes into Ryoku's user_edits overlay, which
# Ryoku lays on top last.
# Writing those paths directly would fight Ryoku's materializer. Files Ryoku
# never ships (kitty/user.conf, btop/themes/estate.theme) go straight in.
{ pkgs, ... }:
let
  userEdits = "ryoku/user_edits";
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

    # Ryoku's zsh integration starts Starship; this is the prompt it reads:
    # Hallow's Estate prompt, with a NixOS glyph added.
    "${userEdits}/starship.toml".source = ../dotfiles/.config/starship.toml;
    "${userEdits}/fastfetch/config.jsonc".source = ../dotfiles/.config/fastfetch/config.jsonc;

    "${userEdits}/yazi/yazi.toml".source = ../dotfiles/.config/yazi/yazi.toml;
    "${userEdits}/yazi/theme.toml".source = ../dotfiles/.config/yazi/theme.toml;

    "${userEdits}/btop/btop.conf".source = ../dotfiles/.config/btop/btop.conf;
    "btop/themes/estate.theme".source = ../dotfiles/.config/btop/themes/estate.theme;

    # Helix is your editor; the package is in the system set, for sudoedit too.
    "helix/config.toml".source = ../dotfiles/.config/helix/config.toml;
    "helix/themes/estate.toml".source = ../dotfiles/.config/helix/themes/estate.toml;
  };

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
