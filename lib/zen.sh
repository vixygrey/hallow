# Zen's Estate stylesheets (the desktop decision). Noctalia renders them from
# the Estate palette into ~/$HALLOW_ZEN_STYLES, through the user templates in
# noctalia/hallow.toml. ./install puts a managed @import of each first in every
# Zen profile's own stylesheet, and turns on the preference Zen needs to read
# them, keeping the rest of each file yours. It never creates a profile: Zen
# makes its first when it first starts. Sourced by ./install.

# Where Noctalia renders the stylesheets, in your home.
HALLOW_ZEN_STYLES=".local/state/hallow/zen"
# Zen's profile folders: the XDG one Zen uses since Firefox 147, then the one
# before it.
HALLOW_ZEN_ROOTS=(.config/zen .zen)
HALLOW_CSS_MARK="/* hallow: ./install manages the next line */"
HALLOW_JS_MARK="// hallow: ./install manages the next line"
HALLOW_ZEN_PREF='user_pref("toolkit.legacyUserProfileCustomizations.stylesheets", true);'

# zen_profiles: print each profile folder a Zen profiles.ini lists, where the
# folder exists. Run in $(...), so a caller follows it with || exit 1.
zen_profiles() {
  local root ini listed dir
  for root in "${HALLOW_ZEN_ROOTS[@]}"; do
    ini="$HALLOW_HOME/$root/profiles.ini"
    [[ -e "$ini" ]] || continue
    listed="$(awk -v root="$HALLOW_HOME/$root" '
      function flush() {
        if (profile && path != "") print (relative ? root "/" path : path)
        profile = 0
      }
      { sub(/\r$/, "") }
      /^\[/ { flush(); profile = ($0 ~ /^\[Profile[0-9]+\]$/); path = ""; relative = 1; next }
      profile && /^Path=/ { path = substr($0, 6) }
      profile && /^IsRelative=/ { relative = (substr($0, 12) != "0") }
      END { flush() }
    ' "$ini")" || die "cannot read $HALLOW_TILDE/$root/profiles.ini."
    while IFS= read -r dir; do
      if [[ -n "$dir" && -d "$dir" ]]; then
        printf '%s\n' "$dir"
      fi
    done <<<"$listed"
  done
}

# zen_want FILE: print FILE as Hallow wants it, from what it holds now (nothing
# when it doesn't exist): every managed line taken out, then Hallow's put back,
# first in a stylesheet, since an @import must come before any other rule, and
# last in user.js. Run in $(...) or to a file, so a caller checks its status.
zen_want() {
  local mark line first=1
  case "$1" in
  */chrome/userChrome.css | */chrome/userContent.css)
    mark="$HALLOW_CSS_MARK"
    line="@import \"$HALLOW_HOME/$HALLOW_ZEN_STYLES/${1##*/}\";"
    ;;
  */user.js)
    mark="$HALLOW_JS_MARK"
    line="$HALLOW_ZEN_PREF"
    first=0
    ;;
  *) die "Hallow manages no Zen lines in '$1'." ;;
  esac
  if ((first)); then
    printf '%s\n%s\n' "$mark" "$line"
  fi
  if [[ -e "$1" ]]; then
    awk -v mark="$mark" 'after { after = 0; next } $0 == mark { after = 1; next } { print }' "$1" ||
      die "awk failed reading $1."
  fi
  if ((! first)); then
    printf '%s\n%s\n' "$mark" "$line"
  fi
}

# plan_zen: set PLAN_ZEN to each profile file whose Hallow lines aren't exactly
# right, and ZEN_NO_PROFILE when Zen has no profile yet.
plan_zen() {
  PLAN_ZEN=()
  ZEN_NO_PROFILE=0
  local profiles dir file have want
  profiles="$(zen_profiles)" || exit 1
  if [[ -z "$profiles" ]]; then
    ZEN_NO_PROFILE=1
    return 0
  fi
  while IFS= read -r dir; do
    for file in "$dir/chrome/userChrome.css" "$dir/chrome/userContent.css" "$dir/user.js"; do
      have=""
      if [[ -e "$file" ]]; then
        have="$(cat -- "$file")" || die "cannot read $file."
      fi
      want="$(zen_want "$file")" || exit 1
      [[ "$have" == "$want" ]] || PLAN_ZEN+=("$file")
    done
  done <<<"$profiles"
}

# zen_shown FILE: print FILE as the plan shows it, with ~ for your home.
zen_shown() {
  if [[ "$1" == "$HALLOW_HOME/"* ]]; then
    printf '%s\n' "$HALLOW_TILDE/${1#"$HALLOW_HOME/"}"
  else
    printf '%s\n' "$1"
  fi
}

apply_zen() {
  local file next
  for file in "${PLAN_ZEN[@]}"; do
    say "Setting Hallow's lines in $(zen_shown "$file")"
    next="$(mktemp)"
    zen_want "$file" >"$next" || exit 1
    mkdir -p -- "${file%/*}"
    cat -- "$next" >"$file"
    rm -f -- "$next"
  done
}

# show_zen: say how Zen gets Estate when it has no profile yet.
show_zen() {
  ((ZEN_NO_PROFILE)) || return 0
  say "Zen has no profile yet, so it gets no Estate stylesheets: start Zen once, then run ./install again."
}
