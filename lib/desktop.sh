# Hallow's files in your home. Sourced by ./install. The desktop decision says
# why each file goes where it does.
#
# CachyOS's edition places its own files in your home from /etc/skel, and they
# stay its: Hallow loads its own file from each with a line lib/edition.sh
# manages (hallow.lua from hyprland.lua, hallow.conf from kitty.conf and
# hallow.zsh from ~/.zshrc), or sits beside it where the program reads a whole
# folder (Noctalia's hallow.toml) or a later file (uwsm's env.d). Umbriel's
# config.toml is Hallow's whole file, since CachyOS ships none; it includes
# Umbriel's own.

# The home the files are placed in. Tests point HOME at a scratch folder.
HALLOW_HOME="$HOME"
HALLOW_USER_MANIFEST=".local/state/hallow/manifest"

# circle|where in your home|the repository's file. An empty circle is every host.
HALLOW_USER_FILES=(
  "|.config/bat/config|dotfiles/.config/bat/config"
  "|.config/bat/themes/Estate.tmTheme|dotfiles/.config/bat/themes/Estate.tmTheme"
  "|.config/btop/btop.conf|dotfiles/.config/btop/btop.conf"
  "|.config/btop/themes/estate.theme|dotfiles/.config/btop/themes/estate.theme"
  "|.config/environment.d/hallow-session.conf|dotfiles/.config/environment.d/hallow-session.conf"
  "|.config/fastfetch/config.jsonc|dotfiles/.config/fastfetch/config.jsonc"
  "|.config/helix/config.toml|dotfiles/.config/helix/config.toml"
  "|.config/helix/themes/estate.toml|dotfiles/.config/helix/themes/estate.toml"
  "|.config/hypr/hallow.lua|dotfiles/.config/hypr/hallow.lua"
  "|.config/kitty/hallow.conf|dotfiles/.config/kitty/hallow.conf"
  "|.config/noctalia/hallow.toml|dotfiles/.config/noctalia/hallow.toml"
  "|.config/noctalia/palettes/Estate.json|theme/noctalia.json"
  "|.config/noctalia/templates/zen-userChrome.css|dotfiles/.config/noctalia/templates/zen-userChrome.css"
  "|.config/noctalia/templates/zen-userContent.css|dotfiles/.config/noctalia/templates/zen-userContent.css"
  "|.config/starship.toml|dotfiles/.config/starship.toml"
  "|.config/umbriel/config.toml|dotfiles/.config/umbriel/config.toml"
  "|.config/uwsm/env.d/hallow|dotfiles/.config/uwsm/env.d/hallow"
  "|.config/vivid/themes/estate.yml|dotfiles/.config/vivid/themes/estate.yml"
  "|.config/yazi/theme.toml|dotfiles/.config/yazi/theme.toml"
  "|.config/yazi/yazi.toml|dotfiles/.config/yazi/yazi.toml"
  "|.config/zsh/hallow.zsh|dotfiles/.config/zsh/hallow.zsh"
  "|Desktop/helix-guide.md|docs/helix-guide.md"
  "terminal|.config/tealdeer/config.toml|dotfiles/.config/tealdeer/config.toml"
  "developer|.config/environment.d/hallow-developer.conf|dotfiles/.config/environment.d/hallow-developer.conf"
  "developer|.config/pnpm/config.yaml|dotfiles/.config/pnpm/config.yaml"
  "developer|.config/uv/uv.toml|dotfiles/.config/uv/uv.toml"
  "other|.config/environment.d/hallow-agents.conf|dotfiles/.config/environment.d/hallow-agents.conf"
  "other|.config/lazydocker/config.yml|dotfiles/.config/lazydocker/config.yml"
  "other|.config/trippy/trippy.toml|dotfiles/.config/trippy/trippy.toml"
  "other|.omp/agent/APPEND_SYSTEM.md|dotfiles/.omp/agent/APPEND_SYSTEM.md"
  "other|.omp/agent/models.yml|dotfiles/.omp/agent/models.yml"
  "other|.omp/agent/themes/estate.json|dotfiles/.omp/agent/themes/estate.json"
)
# circle|where in your home|the repository's file, for files placed once, only
# where nothing is, and then yours: Hallow never compares or replaces them.
# OMP's /settings, /model and theme picker write its config.yml, which starts
# from Hallow's model roles, fallbacks and Estate theme, with its setup wizard off.
# herdr's settings screen writes its config.toml, which starts from the Estate
# palette with its update checks off.
# ~/.npmrc starts empty, so Copilot CLI's sandbox, which hides it, doesn't make
# a missing one a folder; npm login writes it after that.
HALLOW_USER_SEEDS=(
  "other|.config/herdr/config.toml|dotfiles/.config/herdr/config.toml"
  "other|.npmrc|dotfiles/.npmrc"
  "other|.omp/agent/config.yml|dotfiles/.omp/agent/config.yml"
)
# Generated from vivid's Estate theme when ./install runs.
HALLOW_LSCOLORS=".config/environment.d/hallow.conf"

# circle|unit: user units in /etc/systemd/user/ (system/<circle>/) that are
# enabled and started for you.
HALLOW_USER_UNITS=(
  "ai|llama-models.service"
  "ai|llama-server.service"
)

# in_circles CIRCLE: true for an empty circle or one this host turns on.
in_circles() {
  [[ -z "$1" || " ${HALLOW_CIRCLES[*]} " == *" $1 "* ]]
}

# stage_desktop: put every file Hallow would place in your home under
# $HALLOW_STAGE/files, so each can be compared with what your home has.
stage_desktop() {
  HALLOW_STAGE="$(mktemp -d)"
  trap 'rm -rf -- "$HALLOW_STAGE"' EXIT
  local files="$HALLOW_STAGE/files" entry circle path source
  for entry in "${HALLOW_USER_FILES[@]}"; do
    IFS='|' read -r circle path source <<<"$entry"
    in_circles "$circle" || continue
    install -D -m 0644 -- "$HALLOW_ROOT/$source" "$files/$path"
  done

  # llama-server's presets, with the models' folder filled in.
  if in_circles ai; then
    mkdir -p -- "$files/.config/llama.cpp"
    sed "s|@modelsDir@|$HALLOW_HOME/models|g" "$HALLOW_ROOT/dotfiles/.config/llama.cpp/models.ini" \
      >"$files/.config/llama.cpp/models.ini" ||
      die "cannot fill in llama-server's presets."
  fi

  # LS_COLORS needs vivid, which a fresh machine gets from the packages step.
  HALLOW_LSCOLORS_LATE=0
  if command -v vivid >/dev/null 2>&1; then
    stage_lscolors
  else
    HALLOW_LSCOLORS_LATE=1
  fi

}

# stage_lscolors: LS_COLORS from vivid's Estate theme, for every program the
# session starts, through systemd's environment.d.
stage_lscolors() {
  local files="$HALLOW_STAGE/files" colors
  colors="$(vivid generate "$files/.config/vivid/themes/estate.yml")" ||
    die "vivid could not make LS_COLORS from the Estate theme."
  mkdir -p -- "$files/${HALLOW_LSCOLORS%/*}"
  printf "# Written by Hallow's ./install, from vivid's Estate theme.\nLS_COLORS=%s\n" "$colors" \
    >"$files/$HALLOW_LSCOLORS"
}

# staged_paths: set STAGED to every staged file's path in your home, sorted.
staged_paths() {
  local listing
  listing="$(cd -- "$HALLOW_STAGE/files" && find . -type f | sed 's|^\./||' | LC_ALL=C sort)"
  mapfile -t STAGED <<<"$listing"
  if ((HALLOW_LSCOLORS_LATE)); then
    STAGED+=("$HALLOW_LSCOLORS")
    listing="$(printf '%s\n' "${STAGED[@]}" | LC_ALL=C sort)"
    mapfile -t STAGED <<<"$listing"
  fi
}

# plan_desktop: set PLAN_USER_WRITE, PLAN_USER_REMOVE and PLAN_USER_MANIFEST
# as plan_system does for your home, PLAN_USER_SEED to the files placed once
# that are missing, and PLAN_USER_ENABLE to your units that aren't enabled.
plan_desktop() {
  PLAN_USER_WRITE=()
  PLAN_USER_REMOVE=()
  PLAN_USER_MANIFEST=0
  PLAN_USER_SEED=()
  PLAN_USER_ENABLE=()

  local entry circle seed source
  for entry in "${HALLOW_USER_SEEDS[@]}"; do
    IFS='|' read -r circle seed source <<<"$entry"
    in_circles "$circle" || continue
    if [[ ! -e "$HALLOW_HOME/$seed" && ! -L "$HALLOW_HOME/$seed" ]]; then
      PLAN_USER_SEED+=("$entry")
    fi
  done

  stage_desktop
  staged_paths
  local staged=("${STAGED[@]}") path
  for path in "${staged[@]}"; do
    if [[ "$path" == "$HALLOW_LSCOLORS" ]] && ((HALLOW_LSCOLORS_LATE)); then
      PLAN_USER_WRITE+=("$path")
      continue
    fi
    cmp -s -- "$HALLOW_STAGE/files/$path" "$HALLOW_HOME/$path" || PLAN_USER_WRITE+=("$path")
  done

  USER_MANIFEST=()
  if [[ -e "$HALLOW_HOME/$HALLOW_USER_MANIFEST" ]]; then
    local placed=" ${staged[*]} "
    read_user_manifest
    for path in "${USER_MANIFEST[@]}"; do
      [[ "$placed" == *" $path "* ]] || PLAN_USER_REMOVE+=("$path")
    done
  fi
  [[ "${USER_MANIFEST[*]}" == "${staged[*]}" ]] || PLAN_USER_MANIFEST=1

  local unit
  for entry in "${HALLOW_USER_UNITS[@]}"; do
    IFS='|' read -r circle unit <<<"$entry"
    in_circles "$circle" || continue
    systemctl --user is-enabled --quiet -- "$unit" 2>/dev/null || PLAN_USER_ENABLE+=("$unit")
  done
}

# read_user_manifest: set USER_MANIFEST to the paths the manifest in your home
# lists, and stop at a line that isn't a path inside your home.
read_user_manifest() {
  local file="$HALLOW_HOME/$HALLOW_USER_MANIFEST" line number=0
  USER_MANIFEST=()
  while IFS= read -r line || [[ -n "$line" ]]; do
    number=$((number + 1))
    [[ -n "$line" ]] || continue
    [[ "$line" != /* && "$line" != *..* ]] ||
      die "$file:$number: '$line' is not a path Hallow placed in your home."
    USER_MANIFEST+=("$line")
  done <"$file"
}

apply_user_files() {
  local path changed=() entry circle source
  for entry in "${PLAN_USER_SEED[@]}"; do
    IFS='|' read -r circle path source <<<"$entry"
    say "Writing ~/$path, which is yours from now on"
    install -D -m 0600 -- "$HALLOW_ROOT/$source" "$HALLOW_HOME/$path"
  done
  if ((HALLOW_LSCOLORS_LATE)); then
    need vivid "It is in the terminal circle's packages, which ./install has just installed."
    stage_lscolors
  fi
  for path in "${PLAN_USER_WRITE[@]}"; do
    say "Writing ~/$path"
    install -D -m 0644 -- "$HALLOW_STAGE/files/$path" "$HALLOW_HOME/$path"
    changed+=("$path")
  done
  for path in "${PLAN_USER_REMOVE[@]}"; do
    say "Removing ~/$path, which Hallow no longer ships"
    rm -f -- "$HALLOW_HOME/$path"
    changed+=("$path")
  done
  if ((PLAN_USER_MANIFEST)); then
    staged_paths
    mkdir -p -- "$HALLOW_HOME/${HALLOW_USER_MANIFEST%/*}"
    printf '%s\n' "${STAGED[@]}" >"$HALLOW_HOME/$HALLOW_USER_MANIFEST"
  fi
  user_reload_for "${changed[@]}"

  local unit
  for unit in "${PLAN_USER_ENABLE[@]}"; do
    say "Enabling and starting your $unit"
    systemctl --user enable --now -- "$unit"
  done
}

# user_reload_for PATH...: run what each changed or removed path in your home
# needs, once.
user_reload_for() {
  local bat=0 environment=0 presets=0 path
  for path in "$@"; do
    case "$path" in
    .config/bat/themes/*) bat=1 ;;
    .config/environment.d/* | .config/uwsm/*) environment=1 ;;
    .config/llama.cpp/models.ini) presets=1 ;;
    # Hyprland, Umbriel, Noctalia and Luciole read their files again when they
    # change; kitty, zsh and the rest read theirs when they start.
    *) ;;
    esac
  done
  if ((bat)); then
    say "Rebuilding bat's theme cache"
    bat cache --build >/dev/null
  fi
  if ((presets)); then
    say "Restarting llama-server with its new presets"
    systemctl --user try-restart llama-server.service
  fi
  if ((environment)); then
    say "The session's variables in ~/.config/environment.d and ~/.config/uwsm change at your next login."
  fi
}
