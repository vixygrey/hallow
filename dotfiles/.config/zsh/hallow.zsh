# Hallow's zsh settings, which the source line ./install keeps at the end of
# ~/.zshrc loads after CachyOS's cachyos-zsh-config. That config already brings
# oh-my-zsh with fzf's key bindings, autosuggestions, syntax highlighting and
# history substring search. Each helper here starts only when its command is
# installed, so a host without a circle's tools gets no broken one.

# oh-my-zsh's ENABLE_CORRECTION, which CachyOS's config sets, turns on
# correct_all, and zsh then offers to rewrite arguments, such as config to
# .config.
unsetopt correct_all

# The Estate prompt is Hallow's Starship layout, in place of CachyOS's
# Powerlevel10k. Its teardown keeps the zsh prompt protocol's powerlevel9k name;
# it removes Powerlevel10k's hooks, and with them its configuration wizard,
# which would start at the first prompt.
# cachyos-zsh-config first starts Powerlevel10k's instant prompt from its
# cache, which sends this shell's output to a file until one of those hooks
# hands the terminal back, so Powerlevel10k's own command ends it first. The
# cache, and the dump it reads, are removed: nothing refreshes them once
# Powerlevel10k is torn down, and each new shell would start them again.
# CI's System files job checks both, in a terminal.
if (( $+functions[prompt_powerlevel9k_teardown] )); then
  if (( $+functions[p10k] )); then
    p10k clear-instant-prompt
  fi
  rm -f -- "${XDG_CACHE_HOME:-$HOME/.cache}"/p10k-{instant-prompt,dump}-"${(%):-%n}".zsh{,.zwc}
  prompt_powerlevel9k_teardown
fi
if (( $+commands[starship] )); then
  eval "$(starship init zsh)"
fi

# `cd` jumps to folders you've visited, as `z` would.
if (( $+commands[zoxide] )); then
  eval "$(zoxide init zsh --cmd cd)"
fi

# A project's pinned tools, from its mise.toml, on PATH in its folder.
if (( $+commands[mise] )); then
  eval "$(mise activate zsh)"
fi

# fzf's file and folder pickers (Ctrl-T and Alt-C) list through fd, with
# hidden files and without .git.
if (( $+commands[fd] )); then
  export FZF_DEFAULT_COMMAND='fd --hidden --follow --exclude .git'
  export FZF_CTRL_T_COMMAND="$FZF_DEFAULT_COMMAND"
  export FZF_ALT_C_COMMAND='fd --type d --hidden --follow --exclude .git'
fi

# Atuin's history search on Ctrl-R and the Up arrow, in place of fzf's. Accounts
# and sync stay yours: `atuin register` or `atuin login`.
if (( $+commands[atuin] )); then
  eval "$(atuin init zsh)"
fi
# Atuin puts its own search first in the inline suggestions, which then offer
# the newest matching command from all your history, however long. Suggest what
# Tab would complete here, then this shell's history, skipping commands of 50
# characters or more.
ZSH_AUTOSUGGEST_STRATEGY=(completion history)
ZSH_AUTOSUGGEST_HISTORY_IGNORE='?(#c50,)'

# Coding agents set AI_AGENT, and get plain commands and no readout.
if [[ -z "${AI_AGENT:-}" ]]; then
  if (( $+commands[bat] )); then
    alias cat='bat --paging=never'
  fi
  if (( $+commands[eza] )); then
    alias ls='eza --icons'
    alias ll='eza -la --icons --git'
    alias la='eza -a --icons'
    alias lt='eza --tree --icons --level=3'
  fi
  if (( $+commands[btop] )); then
    alias top='btop'
  fi
  if (( $+commands[aria2c] )); then
    alias dl='aria2c'
  fi
  if (( $+commands[yazi] )); then
    alias y='yazi'
  fi
  if (( $+commands[doggo] )); then
    alias dig='doggo'
  fi
  if (( $+commands[duf] )); then
    alias df='duf'
  fi

  # The Estate readout, at the start of each interactive shell.
  if [[ -o interactive ]] && (( $+commands[fastfetch] )); then
    fastfetch
  fi
fi

# Your own settings, which ./install never touches, last, so they win.
if [[ -r ~/.zshrc.local ]]; then
  source ~/.zshrc.local
fi
