# Hallow's files in your home, the Estate look, and the Ryoku settings Hallow
# changes. Sourced by ./install. The desktop decision says why each file goes
# where it does.
#
# Ryoku owns the desktop and ~/.config/ryoku. Hallow places its own copy of a
# file only where Ryoku ships none, or where Ryoku's way in for that file is a
# copy of Hallow's: a fork in ~/.config/ryoku/user_edits/ for a file Ryoku lays
# on every update, and kitty/user.conf, which Ryoku's kitty.conf includes last.
# Fastfetch's config and starship.toml are Ryoku's seeds, which the Estate rice
# and Ryoku's Starship layouts fill in.

# The home the files are placed in. Tests point HOME at a scratch folder.
HALLOW_HOME="$HOME"
HALLOW_USER_MANIFEST=".local/state/hallow/manifest"
# A copy of what the Estate look was last applied from, so it's applied again
# only when one of Hallow's inputs changes, and a change made in Ryoku's Hub
# stays until then.
HALLOW_LOOK_STATE=".local/state/hallow/look"

# circle|where in your home|the repository's file. An empty circle is every host.
HALLOW_USER_FILES=(
  "|.config/bat/config|ryoku/bat/config"
  "|.config/bat/themes/Estate.tmTheme|dotfiles/.config/bat/themes/Estate.tmTheme"
  "|.config/btop/themes/estate.theme|dotfiles/.config/btop/themes/estate.theme"
  "|.config/helix/config.toml|dotfiles/.config/helix/config.toml"
  "|.config/helix/themes/estate.toml|dotfiles/.config/helix/themes/estate.toml"
  "|.config/kitty/user.conf|dotfiles/.config/kitty/kitty.conf"
  "|.config/ryoku/user_edits/btop/btop.conf|dotfiles/.config/btop/btop.conf"
  "|.config/ryoku/user_edits/pip/pip.conf|ryoku/pip/pip.conf"
  "|.config/ryoku/user_edits/yazi/yazi.toml|dotfiles/.config/yazi/yazi.toml"
  "|.config/starship/layouts/estate.toml|dotfiles/.config/starship.toml"
  "|.config/vivid/themes/estate.yml|dotfiles/.config/vivid/themes/estate.yml"
  "|.config/yazi/theme.toml|dotfiles/.config/yazi/theme.toml"
  "|Desktop/helix-guide.md|docs/helix-guide.md"
  "developer|.config/environment.d/hallow-developer.conf|ryoku/environment.d/hallow-developer.conf"
  "developer|.config/pnpm/config.yaml|dotfiles/.config/pnpm/config.yaml"
  "developer|.config/uv/uv.toml|dotfiles/.config/uv/uv.toml"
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
HALLOW_USER_SEEDS=(
  "other|.omp/agent/config.yml|dotfiles/.omp/agent/config.yml"
)
# Generated from the files above when ./install runs.
HALLOW_THEME_DIR=".local/share/ryoku/themes/estate"
HALLOW_LSCOLORS=".config/environment.d/hallow.conf"

# circle|unit: user units in /etc/systemd/user/ (system/<circle>/) that are
# enabled and started for you.
HALLOW_USER_UNITS=(
  "ai|llama-models.service"
  "ai|llama-server.service"
)

# Helix is the editor: the Estate rice sets EDITOR and VISUAL, and the editor
# Ryoku's launcher opens.
HALLOW_EDITOR="hx"
HALLOW_EDITOR_APP="kitty -e hx"
# Ryoku's palette engine leaves Yazi alone, so Hallow's yazi theme stays.
# Ryoku merges this into its per-app list, keeping your other choices.
HALLOW_MATUGEN='{"templates":{"yazi":false}}'

# in_circles CIRCLE: true for an empty circle or one this host turns on.
in_circles() {
  [[ -z "$1" || " ${HALLOW_CIRCLES[*]} " == *" $1 "* ]]
}

# stage_desktop: put every file Hallow would place in your home under
# $HALLOW_STAGE/files, and what the Estate look is applied from under
# $HALLOW_STAGE/look, so both can be compared with what the machine has.
stage_desktop() {
  HALLOW_STAGE="$(mktemp -d)"
  trap 'rm -rf -- "$HALLOW_STAGE"' EXIT
  local files="$HALLOW_STAGE/files" look="$HALLOW_STAGE/look" entry circle path source
  for entry in "${HALLOW_USER_FILES[@]}"; do
    IFS='|' read -r circle path source <<<"$entry"
    in_circles "$circle" || continue
    install -D -m 0644 -- "$HALLOW_ROOT/$source" "$files/$path"
  done

  # The Estate colours as a Ryoku colour theme, from theme/palette.json.
  mkdir -p -- "$files/$HALLOW_THEME_DIR"
  jq '.colors as $c | {dark: {
      mPrimary: $c.lilac, mOnPrimary: $c.bg,
      mSecondary: $c.blush, mOnSecondary: $c.bg,
      mTertiary: $c.rose, mOnTertiary: $c.bg,
      mError: $c.red, mOnError: $c.bg,
      mSurface: $c.bg, mOnSurface: $c.fg,
      mSurfaceVariant: $c.panel, mOnSurfaceVariant: $c.muted,
      mOutline: $c.selection, mShadow: $c.black}}' \
    "$HALLOW_ROOT/theme/palette.json" >"$files/$HALLOW_THEME_DIR/scheme.json" ||
    die "cannot make the Estate colour theme from theme/palette.json."
  printf '{"label": "Estate", "provider": "local"}\n' >"$files/$HALLOW_THEME_DIR/meta.json"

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

  mkdir -p -- "$look"
  cp -- "$HALLOW_ROOT/ryoku/rices/estate/rice.json" "$look/rice.json"
  cp -- "$HALLOW_ROOT/dotfiles/.config/fastfetch/config.jsonc" "$look/fastfetch.jsonc"
  cp -- "$files/.config/starship/layouts/estate.toml" "$look/starship.toml"
  cp -- "$files/$HALLOW_THEME_DIR/scheme.json" "$look/scheme.json"
  printf 'editor=%s\neditor app=%s\npalette engine=%s\n' \
    "$HALLOW_EDITOR" "$HALLOW_EDITOR_APP" "$HALLOW_MATUGEN" >"$look/settings"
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
# as plan_system does for your home, PLAN_VAULT when Ryoku's vault is still
# wired into the coding agents, PLAN_KEYRING when the keyring doesn't unlock at
# login, PLAN_LOOK when the Estate look's inputs changed since it was last
# applied, and HALLOW_SESSION when this runs inside a Ryoku session, which the
# keyring and the look need.
plan_desktop() {
  PLAN_USER_WRITE=()
  PLAN_USER_REMOVE=()
  PLAN_USER_MANIFEST=0
  PLAN_VAULT=0
  PLAN_KEYRING=0
  PLAN_LOOK=0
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

  [[ -e "$HALLOW_HOME/.local/state/ryoku/vault-unwired" ]] || PLAN_VAULT=1

  keyring_mode
  if [[ "$KEYRING_MODE" != unlock-on-login ]]; then
    PLAN_KEYRING=1
    check_no_autologin
  fi

  if [[ -d "$HALLOW_HOME/$HALLOW_LOOK_STATE" ]]; then
    local status=0
    diff -r -q -- "$HALLOW_STAGE/look" "$HALLOW_HOME/$HALLOW_LOOK_STATE" >/dev/null || status=$?
    case "$status" in
    0) ;;
    1) PLAN_LOOK=1 ;;
    *) die "cannot compare the Estate look with $HALLOW_HOME/$HALLOW_LOOK_STATE (diff exit $status)." ;;
    esac
  else
    PLAN_LOOK=1
  fi

  local unit
  for entry in "${HALLOW_USER_UNITS[@]}"; do
    IFS='|' read -r circle unit <<<"$entry"
    in_circles "$circle" || continue
    systemctl --user is-enabled --quiet -- "$unit" 2>/dev/null || PLAN_USER_ENABLE+=("$unit")
  done

  HALLOW_SESSION=0
  if systemctl --user is-active --quiet ryoku-session.target 2>/dev/null; then
    HALLOW_SESSION=1
  fi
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

# keyring_mode: set KEYRING_MODE to the keyring mode Ryoku recorded, or to
# nothing when it recorded none. It sets a variable rather than printing, so
# that die stops the install.
keyring_mode() {
  local file="$HALLOW_HOME/.config/ryoku/keyring.json"
  KEYRING_MODE=""
  [[ -e "$file" ]] || return 0
  KEYRING_MODE="$(jq -r '.mode // empty' "$file")" ||
    die "cannot read the keyring mode from $file." \
      "Fix or remove it, then run ./install again; Ryoku writes it afresh when the mode is set."
}

# check_no_autologin: unlock-on-login unlocks the keyring with the password you
# sign in with, so SDDM must ask for one.
check_no_autologin() {
  local files=() file
  for file in "$HALLOW_SYSROOT/etc/sddm.conf" "$HALLOW_SYSROOT"/etc/sddm.conf.d/*.conf; do
    [[ -e "$file" ]] && files+=("$file")
  done
  ((${#files[@]})) || return 0
  if awk '/^[[:space:]]*\[/ { autologin = ($0 ~ /^[[:space:]]*\[Autologin\]/) }
      autologin && /^[[:space:]]*User[[:space:]]*=[[:space:]]*[^[:space:]]/ { found = 1 }
      END { exit !found }' "${files[@]}"; then
    die "SDDM signs you in automatically, so there is no password to unlock the keyring with." \
      "Remove User= from the [Autologin] section in $HALLOW_SYSROOT/etc/sddm.conf.d, then run ./install again."
  fi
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
  local materialize=0 bat=0 environment=0 presets=0 path
  for path in "$@"; do
    case "$path" in
    .config/ryoku/user_edits/*) materialize=1 ;;
    .config/bat/themes/*) bat=1 ;;
    .config/environment.d/*) environment=1 ;;
    .config/llama.cpp/models.ini) presets=1 ;;
    *) ;;
    esac
  done
  if ((materialize)); then
    say "Laying Hallow's forks over Ryoku's files"
    ryoku materialize
  fi
  if ((bat)); then
    say "Rebuilding bat's theme cache"
    bat cache --build >/dev/null
  fi
  if ((presets)); then
    say "Restarting llama-server with its new presets"
    systemctl --user try-restart llama-server.service
  fi
  if ((environment)); then
    say "The variables in ~/.config/environment.d change at your next login."
  fi
}

apply_vault() {
  say "Unwiring Ryoku's vault from the coding agents"
  ryoku vault unwire
}

apply_keyring() {
  say "Unlocking the keyring at login"
  ryoku keyring set unlock-on-login
}

# apply_look: the palette engine's per-app list, the Estate rice with Hallow's
# editor merged into your environment and default apps, the Starship layout,
# then the colour theme, last, so the rice can't leave another theme selected.
apply_look() {
  local rices="$HALLOW_HOME/.config/ryoku/rices/estate" desktop="$HALLOW_HOME/.config/ryoku/desktop.json"
  local current='{}'
  if [[ -e "$desktop" ]]; then
    current="$(jq -c . "$desktop")" || die "cannot read Ryoku's settings in $desktop."
  fi

  say "Applying the Estate look"
  ryoku-hub matugen set "$HALLOW_MATUGEN"

  # The rice's env and apps layers replace those lists whole, so they carry
  # your current entries, with only Hallow's editor added or changed.
  mkdir -p -- "$rices"
  jq --argjson current "$current" --arg editor "$HALLOW_EDITOR" --arg app "$HALLOW_EDITOR_APP" '
    ([$current.desktop // {}] + [($current.wm // {})[] | objects]) as $sections
    | ($sections | map(.env // empty) | last // []) as $env
    | ($sections | map(.apps // empty) | last // {}) as $apps
    | .layers.env = ([$env[] | select(.key != "EDITOR" and .key != "VISUAL")]
        + [{key: "EDITOR", value: $editor}, {key: "VISUAL", value: $editor}])
    | .layers.apps = ($apps + {editor: $app})' \
    "$HALLOW_STAGE/look/rice.json" >"$rices/rice.json" ||
    die "cannot write the Estate rice to $rices/rice.json."
  install -m 0644 -- "$HALLOW_STAGE/look/fastfetch.jsonc" "$rices/fastfetch.jsonc"
  ryoku-hub rice apply estate input env apps
  # Ryoku ignores a failed copy of the rice's Fastfetch config, so check it.
  cmp -s -- "$HALLOW_STAGE/look/fastfetch.jsonc" "$HALLOW_HOME/.config/fastfetch/config.jsonc" ||
    die "the Estate rice did not install Hallow's Fastfetch config at ~/.config/fastfetch/config.jsonc."
  # Fixed palettes show the readout and the prompt in Hallow's own colours.
  ryoku-hub fastfetch palette fixed
  ryoku-hub starship set estate
  ryoku-hub starship palette fixed
  ryoku-shell theme estate

  rm -rf -- "$HALLOW_HOME/$HALLOW_LOOK_STATE"
  mkdir -p -- "$HALLOW_HOME/$HALLOW_LOOK_STATE"
  cp -R -- "$HALLOW_STAGE/look/." "$HALLOW_HOME/$HALLOW_LOOK_STATE/"
}
