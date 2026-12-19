# Your shell, your terminal, and the Estate sigils for the tools every host has.
# Home Manager writes each sigil where its tool reads it (the desktop decision).
{ pkgs, ... }:
{
  imports = [ ./zen.nix ];

  home.stateVersion = "26.11";

  home.packages = with pkgs; [
    ripgrep
    fd
    jq
    btop
    eza
    yazi
    fastfetch
    kitty
  ];

  home.sessionVariables = {
    EDITOR = "hx";
    VISUAL = "hx";
    # `go install` and `cargo install` put programs in ~/.local/bin.
    GOBIN = "$HOME/.local/bin";
    CARGO_INSTALL_ROOT = "$HOME/.local";
  };
  home.sessionPath = [ "$HOME/.local/bin" ];

  xdg.configFile = {
    "kitty/kitty.conf".source = ../dotfiles/.config/kitty/kitty.conf;

    "btop/btop.conf".source = ../dotfiles/.config/btop/btop.conf;
    "btop/themes/estate.theme".source = ../dotfiles/.config/btop/themes/estate.theme;

    "yazi/yazi.toml".source = ../dotfiles/.config/yazi/yazi.toml;
    "yazi/theme.toml".source = ../dotfiles/.config/yazi/theme.toml;

    "fastfetch/config.jsonc".source = ../dotfiles/.config/fastfetch/config.jsonc;
    "starship.toml".source = ../dotfiles/.config/starship.toml;

    # Helix is your editor; the package is in the system set, for sudoedit too.
    "helix/config.toml".source = ../dotfiles/.config/helix/config.toml;
    "helix/themes/estate.toml".source = ../dotfiles/.config/helix/themes/estate.toml;
  };

  # A reference to keep at hand while Helix becomes muscle memory.
  home.file."Desktop/helix-guide.md".source = ../docs/helix-guide.md;

  # The prompt, and the shell helpers each of these starts in zsh. Starship
  # reads Hallow's starship.toml above, so it has no settings here.
  programs.starship.enable = true;
  # `cd` jumps to directories you've visited, as `z` would.
  programs.zoxide = {
    enable = true;
    options = [
      "--cmd"
      "cd"
    ];
  };
  programs.fzf = {
    enable = true;
    defaultCommand = "fd --hidden --follow --exclude .git";
    fileWidget.command = "fd --hidden --follow --exclude .git";
    changeDirWidget.command = "fd --type d --hidden --follow --exclude .git";
  };
  programs.mise.enable = true;

  programs.zsh = {
    enable = true;
    autosuggestion.enable = true;
    syntaxHighlighting.enable = true;
    initContent = ''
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

        # Hallow's system readout, as each new terminal opens.
        fastfetch
      fi

      # Anything you haven't declared yet. Not managed by Home Manager.
      [[ -r "$HOME/.zshrc.local" ]] && source "$HOME/.zshrc.local"
    '';
  };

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
