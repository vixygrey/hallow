# Hallow's Ryoku shell integration. Source this file from an interactive zsh.

# Keep package-manager binaries in stable user-owned locations.
export PNPM_HOME="${PNPM_HOME:-$HOME/.local/share/hallow/pnpm}"
typeset -U path PATH
path=(
  "$HOME/.local/bin"
  "$HOME/.local/share/hallow/pnpm/bin"
  "$PNPM_HOME/bin"
  $path
)
export PATH
export UV_TOOL_BIN_DIR="${UV_TOOL_BIN_DIR:-$HOME/.local/bin}"

export BAT_THEME="${BAT_THEME:-Dracula-Sakura}"
if [[ -z "${STARSHIP_CONFIG+x}" && -r "$HOME/.config/hallow/starship.toml" ]]; then
  export STARSHIP_CONFIG="$HOME/.config/hallow/starship.toml"
fi
export EDITOR="${EDITOR:-micro}"
export VISUAL="${VISUAL:-$EDITOR}"

if command -v vivid >/dev/null 2>&1 && [[ -z "$LS_COLORS" ]]; then
  export LS_COLORS="$(vivid generate dracula)"
fi

if [[ -o interactive && -z "${AI_AGENT:-}" ]]; then
  command -v bat >/dev/null 2>&1 && alias cat='bat --paging=never'
  if command -v eza >/dev/null 2>&1; then
    alias ls='eza --icons'
    alias ll='eza -la --icons --git'
    alias la='eza -a --icons'
    alias lt='eza --tree --icons --level=3'
  fi
  command -v btop >/dev/null 2>&1 && alias top='btop'
  command -v aria2c >/dev/null 2>&1 && alias dl='aria2c'
  command -v yazi >/dev/null 2>&1 && alias y='yazi'
  command -v gping >/dev/null 2>&1 && alias ping='gping'
  command -v doggo >/dev/null 2>&1 && alias dig='doggo'
  command -v duf >/dev/null 2>&1 && alias df='duf'
fi

if [[ -o interactive && -t 0 && -t 1 ]]; then
  autoload -Uz compinit
  compinit -i -D
  command -v mise >/dev/null 2>&1 && eval "$(mise activate zsh)"
  if [[ -z "${AI_AGENT:-}" ]]; then
    # Granted's assume script must be sourced to change credentials in this shell.
    # Prefer the newest release Hallow installed, then any assume script on PATH.
    assume() {
      local -a found=("$HOME"/.local/share/hallow/apps/granted/*/assume(Nn.))
      local script="${found[-1]-}"
      if [[ -z "$script" ]]; then
        script="$(whence -p assume 2>/dev/null)"
      fi
      if [[ -z "$script" ]]; then
        print -u2 -- "assume: Granted's assume script isn't installed. Summon granted with Hallow first."
        return 127
      fi
      # Tell Granted it is sourced, so it returns instead of exiting your shell
      # and never offers to edit your shell configuration.
      local GRANTED_RETURN_STATUS=true
      export GRANTED_ALIAS_CONFIGURED=true
      source "$script" "$@"
    }
  fi
  command -v starship >/dev/null 2>&1 && eval "$(starship init zsh)"
  [[ -r /usr/share/zsh/plugins/zsh-autosuggestions/zsh-autosuggestions.zsh ]] &&
    source /usr/share/zsh/plugins/zsh-autosuggestions/zsh-autosuggestions.zsh
  if [[ -z "${AI_AGENT:-}" ]]; then
    command -v fzf >/dev/null 2>&1 && source <(fzf --zsh)
    command -v zoxide >/dev/null 2>&1 && eval "$(zoxide init zsh)"
    command -v atuin >/dev/null 2>&1 && eval "$(atuin init zsh)"
  fi
  [[ -r /usr/share/zsh/plugins/zsh-syntax-highlighting/zsh-syntax-highlighting.zsh ]] &&
    source /usr/share/zsh/plugins/zsh-syntax-highlighting/zsh-syntax-highlighting.zsh
  if [[ -z "${AI_AGENT:-}" && -r "$HOME/.config/hallow/fastfetch/config.jsonc" ]] &&
    command -v fastfetch >/dev/null 2>&1; then
    fastfetch --config "$HOME/.config/hallow/fastfetch/config.jsonc"
  fi
fi
