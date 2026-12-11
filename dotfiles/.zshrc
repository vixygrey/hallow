# Drawn by Hallow: managed Ryoku defaults. Put personal shell customizations in ~/.zshrc.local.
[[ -r "${XDG_CONFIG_HOME:-$HOME/.config}/hallow/setup.zsh" ]] && source "${XDG_CONFIG_HOME:-$HOME/.config}/hallow/setup.zsh"
[[ -r "$HOME/.zshrc.local" ]] && source "$HOME/.zshrc.local"
