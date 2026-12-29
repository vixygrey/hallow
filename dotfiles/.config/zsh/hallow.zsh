# Hallow's zsh settings, which the source line ./install keeps at the end of
# ~/.zshrc loads after CachyOS's cachyos-zsh-config.

# oh-my-zsh's ENABLE_CORRECTION, which CachyOS's config sets, turns on
# correct_all, and zsh then offers to rewrite arguments, such as config to
# .config.
unsetopt correct_all

# The Estate prompt is Hallow's Starship layout, in place of CachyOS's
# Powerlevel10k.
if (( $+functions[prompt_powerlevel10k_teardown] )); then
  prompt_powerlevel10k_teardown
fi
eval "$(starship init zsh)"

# Your own settings, which ./install never touches.
if [[ -r ~/.zshrc.local ]]; then
  source ~/.zshrc.local
fi

# The Estate readout, at the start of each interactive shell.
fastfetch
