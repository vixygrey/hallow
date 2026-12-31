# What Hallow changes in CachyOS's Hyprland and Noctalia edition beyond its own
# files: a line Hallow manages in a file the edition owns, the login screen's
# settings, the plain Hyprland session, ufw, your login shell and your default
# apps. Sourced by ./install. The desktop and host-hardening decisions say why.

# The comment that marks each line Hallow manages, on the line before it. Lua
# comments start with "--".
HALLOW_MARK="# hallow: ./install manages the next line"
HALLOW_LUA_MARK="-- hallow: ./install manages the next line"

# Every file Hallow manages lines in.
HALLOW_MANAGED=(pacman pam hyprland kitty zsh)

# Shown for your home in the plan, where ~ stands for it.
HALLOW_TILDE='~'

# managed_target ID: set TARGET to the file, SHOWN to its path as the plan shows
# it, MARK to its mark, LINES to the lines Hallow keeps there and ROOT to 1 for
# a file outside your home. The edition's files in your home come from
# /etc/skel when your user is made, so REL is a home file's path in both.
managed_target() {
  MARK="$HALLOW_MARK"
  ROOT=0
  REL=""
  case "$1" in
  # pacman never installs the plain Hyprland session, which starts Hyprland
  # without your user manager's environment and which the login screen would
  # offer; NoExtract is read only in [options]. The uwsm-managed session still
  # finds the entry it runs in Hallow's hidden copy, from system/base.
  pacman)
    SHOWN="/etc/pacman.conf"
    ROOT=1
    LINES=("NoExtract = usr/share/wayland-sessions/hyprland.desktop")
    ;;
  # Your login password unlocks the Login keyring.
  pam)
    SHOWN="/etc/pam.d/greetd"
    ROOT=1
    LINES=("auth       optional     pam_gnome_keyring.so" "session    optional     pam_gnome_keyring.so auto_start")
    ;;
  hyprland)
    REL=".config/hypr/hyprland.lua"
    MARK="$HALLOW_LUA_MARK"
    LINES=('require("hallow")')
    ;;
  kitty)
    REL=".config/kitty/kitty.conf"
    LINES=("include hallow.conf")
    ;;
  zsh)
    REL=".zshrc"
    LINES=("source ~/.config/zsh/hallow.zsh")
    ;;
  *) die "Hallow manages no lines for '$1'." ;;
  esac
  if ((ROOT)); then
    TARGET="$HALLOW_SYSROOT$SHOWN"
  else
    TARGET="$HALLOW_HOME/$REL"
    SHOWN="$HALLOW_TILDE/$REL"
  fi
}

# managed_pairs FILE MARK: print each MARK line in FILE with the line after it.
managed_pairs() {
  awk -v mark="$2" 'after { print; after = 0; next } $0 == mark { print; after = 1 }' "$1"
}

# managed_want: print MARK before each of LINES, as managed_pairs prints them.
managed_want() {
  local line
  for line in "${LINES[@]}"; do
    printf '%s\n%s\n' "$MARK" "$line"
  done
}

# plan_managed: set PLAN_MANAGED to every file whose managed lines aren't
# exactly Hallow's, once each.
plan_managed() {
  PLAN_MANAGED=()
  local id have want status
  for id in "${HALLOW_MANAGED[@]}"; do
    managed_target "$id"
    if [[ ! -r "$TARGET" ]]; then
      if ((ROOT)); then
        die "cannot read $SHOWN, which CachyOS's edition installs."
      fi
      die "cannot read $SHOWN, which CachyOS's edition places in a new user's home from /etc/skel." \
        "Copy it from /etc/skel/$REL, then run ./install again."
    fi
    status=0
    have="$(managed_pairs "$TARGET" "$MARK")" || status=$?
    ((status == 0)) || die "awk failed (exit $status) reading $SHOWN."
    want="$(managed_want)"
    [[ "$have" == "$want" ]] || PLAN_MANAGED+=("$id")
  done
}

# managed_write ID: print the file with every managed line taken out and
# Hallow's put back: NoExtract first in [options], the keyring's auth line after
# the last auth line and its session line last, and the rest at the end.
managed_write() {
  local line="" session=""
  case "$1" in
  pam)
    line="${LINES[0]}"
    session="${LINES[1]}"
    ;;
  *) line="${LINES[0]}" ;;
  esac
  awk -v mark="$MARK" -v id="$1" -v line="$line" -v session="$session" '
    after { after = 0; next }
    $0 == mark { after = 1; next }
    { kept[++n] = $0 }
    id == "pacman" && !options && /^[[:space:]]*\[options\][[:space:]]*$/ { options = n }
    id == "pam" && /^[[:space:]]*auth[[:space:]]/ { auth = n }
    END {
      if (id == "pacman" && !options) exit 3
      if (id == "pam" && !auth) exit 4
      for (i = 1; i <= n; i++) {
        print kept[i]
        if ((id == "pacman" && i == options) || (id == "pam" && i == auth)) { print mark; print line }
      }
      if (id == "pam") { print mark; print session }
      else if (id != "pacman") { print mark; print line }
    }
  ' "$TARGET"
}

apply_managed() {
  local id next status
  for id in "${PLAN_MANAGED[@]}"; do
    managed_target "$id"
    say "Setting Hallow's lines in $SHOWN"
    next="$(mktemp)"
    status=0
    managed_write "$id" >"$next" || status=$?
    case "$status" in
    0) ;;
    3) die "$SHOWN has no [options] section to add Hallow's NoExtract line to." ;;
    4) die "$SHOWN has no auth line to add the keyring's after." ;;
    *) die "awk failed (exit $status) rewriting $SHOWN." ;;
    esac
    if ((ROOT)); then
      sudo install -m 0644 -- "$next" "$TARGET"
    else
      cat -- "$next" >"$TARGET"
    fi
    rm -f -- "$next"
  done
}

# The files CachyOS's edition puts in a new user's home, and the record of
# each one's hash when ./install last saw them. A package update changes only
# /etc/skel, so ./install names each file that changed or arrived there since,
# for you to merge into your home by hand.
HALLOW_SKEL="/etc/skel"
HALLOW_SKEL_SEEN=".local/state/hallow/skel"

# plan_skel: set SKEL_NOW to a sha256sum line for each file in /etc/skel,
# PLAN_SKEL_CHANGED to the files that changed or arrived since the record, and
# PLAN_SKEL_RECORD when the record isn't SKEL_NOW. With no record yet, the
# files as they are now become it, and none is named.
plan_skel() {
  local skel="$HALLOW_SYSROOT$HALLOW_SKEL" seen="$HALLOW_HOME/$HALLOW_SKEL_SEEN"
  PLAN_SKEL_CHANGED=()
  PLAN_SKEL_RECORD=0
  [[ -d "$skel" ]] || die "cannot read $HALLOW_SKEL, where CachyOS's edition keeps a new user's files."
  SKEL_NOW="$(cd -- "$skel" && find . -type f -print0 | LC_ALL=C sort -z | xargs -0r sha256sum)" ||
    die "cannot hash the files in $HALLOW_SKEL."
  if [[ ! -e "$seen" ]]; then
    [[ -z "$SKEL_NOW" ]] || PLAN_SKEL_RECORD=1
    return 0
  fi
  local recorded line
  recorded="$(cat -- "$seen")"
  [[ "$recorded" == "$SKEL_NOW" ]] && return 0
  PLAN_SKEL_RECORD=1
  while IFS= read -r line; do
    [[ -n "$line" ]] || continue
    grep -qxF -- "$line" <<<"$recorded" || PLAN_SKEL_CHANGED+=("${line#*  ./}")
  done <<<"$SKEL_NOW"
}

apply_skel() {
  ((PLAN_SKEL_RECORD)) || return 0
  say "Recording the files in $HALLOW_SKEL in $HALLOW_TILDE/$HALLOW_SKEL_SEEN"
  mkdir -p -- "$HALLOW_HOME/${HALLOW_SKEL_SEEN%/*}"
  printf '%s\n' "$SKEL_NOW" >"$HALLOW_HOME/$HALLOW_SKEL_SEEN"
}

# show_skel: name each file in /etc/skel that changed or arrived since
# ./install last saw it, with the command that shows what to merge.
show_skel() {
  ((${#PLAN_SKEL_CHANGED[@]} > 0)) || return 0
  say "CachyOS's edition changed these files in $HALLOW_SKEL since ./install last saw them." \
    "Your home keeps its own copies, so merge what you want from each by hand:"
  local rel
  for rel in "${PLAN_SKEL_CHANGED[@]}"; do
    if [[ -e "$HALLOW_HOME/$rel" ]]; then
      say "  diff $HALLOW_TILDE/$rel $HALLOW_SKEL/$rel"
    else
      say "  cp $HALLOW_SKEL/$rel $HALLOW_TILDE/$rel   (new, and not in your home)"
    fi
  done
}

# The files the edition's packages own that Hallow changes. pacman keeps your
# copy of each through updates and puts a changed default beside it as .pacnew.
HALLOW_PACNEW_FILES=(/etc/pacman.conf /etc/pam.d/greetd /var/lib/noctalia-greeter/greeter.toml)

# plan_pacnew: set PACNEW to each of those files with a .pacnew beside it.
plan_pacnew() {
  PACNEW=()
  local path
  for path in "${HALLOW_PACNEW_FILES[@]}"; do
    # The greeter's folder is readable only by the greeter, so sudo looks.
    if sudo test -e "$HALLOW_SYSROOT$path.pacnew"; then
      PACNEW+=("$path")
    fi
  done
}

show_pacnew() {
  ((${#PACNEW[@]} > 0)) || return 0
  say "pacman left a new default beside files Hallow changes." \
    "Merge what you want from each into your copy, delete the .pacnew, then run ./install again:"
  local path
  for path in "${PACNEW[@]}"; do
    say "  sudo diff $path $path.pacnew"
  done
}

# The plain Hyprland session's packaged file, which pacman installed before
# Hallow's NoExtract line kept it out. Hallow's hidden copy in
# /usr/local/share/wayland-sessions takes its place.
HALLOW_PLAIN_SESSION="/usr/share/wayland-sessions/hyprland.desktop"

# The login screen's settings, a file cachyos-hypr-noctalia installs and pacman
# keeps through updates. Only the greeter's user can read it, so ./install reads
# and writes it with sudo.
HALLOW_GREETER="/var/lib/noctalia-greeter/greeter.toml"
HALLOW_GREETD="/etc/greetd/config.toml"

# toml_get SECTION KEY: print KEY's value in [SECTION] of standard input, as it
# is written.
toml_get() {
  awk -v name="$1" -v key="$2" '
    /^[[:space:]]*\[/ { here = ($0 ~ ("^[[:space:]]*\\[" name "\\][[:space:]]*$")); next }
    here && $0 ~ ("^[[:space:]]*" key "[[:space:]]*=") {
      sub(/^[^=]*=[[:space:]]*/, "")
      sub(/[[:space:]]*$/, "")
      print
      exit
    }
  '
}

# toml_set SECTION KEY VALUE: print standard input with KEY in [SECTION] set to
# VALUE, written as it goes in the file, adding the key or the section when
# they're missing.
toml_set() {
  awk -v name="$1" -v key="$2" -v value="$3" '
    function header(s) { return s ~ ("^[[:space:]]*\\[" name "\\][[:space:]]*$") }
    /^[[:space:]]*\[/ {
      if (here && !done) { print key " = " value; done = 1 }
      here = header($0)
      if (here) seen = 1
      print
      next
    }
    here && $0 ~ ("^[[:space:]]*" key "[[:space:]]*=") { if (!done) print key " = " value; done = 1; next }
    { print }
    END {
      if (here && !done) { print key " = " value; done = 1 }
      if (!seen) { print ""; print "[" name "]"; print key " = " value }
    }
  '
}

# pam_auth_uses_fprintd SERVICE: true when the auth stack of SERVICE in
# /etc/pam.d runs pam_fprintd.so. It reads auth and -auth lines, skipping
# comments, and follows include and substack controls and @include lines to
# the files they name, reading each file once, so a loop ends. A control in
# brackets, such as [success=1 default=ignore], is read whole. A file the
# stack names that doesn't exist stops the install, since PAM would fail on it
# too.
pam_auth_uses_fprintd() {
  local -A seen=()
  local queue=("$1") name file line type rest control module
  while ((${#queue[@]})); do
    name="${queue[0]}"
    queue=("${queue[@]:1}")
    [[ -z "${seen[$name]:-}" ]] || continue
    seen[$name]=1
    if [[ "$name" == /* ]]; then
      file="$HALLOW_SYSROOT$name"
    else
      file="$HALLOW_SYSROOT/etc/pam.d/$name"
    fi
    [[ -r "$file" ]] ||
      die "cannot read ${file#"$HALLOW_SYSROOT"}, in the PAM stack of $1."
    while IFS= read -r line || [[ -n "$line" ]]; do
      line="${line%%#*}"
      read -r type rest <<<"$line"
      if [[ "$type" == "@include" ]]; then
        read -r module _ <<<"$rest"
        [[ -z "$module" ]] || queue+=("$module")
        continue
      fi
      [[ "$type" == auth || "$type" == -auth ]] || continue
      if [[ "$rest" == \[* ]]; then
        control="${rest%%]*}]"
        rest="${rest#*]}"
      else
        read -r control rest <<<"$rest"
      fi
      read -r module _ <<<"$rest"
      [[ -n "$module" ]] || continue
      case "$control" in
      include | substack) queue+=("$module") ;;
      *) [[ "${module##*/}" != pam_fprintd.so ]] || return 0 ;;
      esac
    done <"$file"
  done
  return 1
}

# plan_edition: set PLAN_GREETER when the login screen's default session or its
# empty-password setting isn't Hallow's, PLAN_HIDE_SESSION when the plain
# Hyprland session's file is installed, PLAN_UFW to the ufw packages installed,
# PLAN_SHELL when your login shell isn't zsh, and PLAN_DEFAULTS to the default
# apps that aren't Zen and Luciole.
plan_edition() {
  check_no_autologin

  local greeter="$HALLOW_SYSROOT$HALLOW_GREETER" current
  current="$(sudo cat -- "$greeter")" ||
    die "cannot read $HALLOW_GREETER, the login screen's settings, which cachyos-hypr-noctalia installs."
  GREETER_SESSION="\"${HALLOW_SESSION_NAMES[$HALLOW_SESSION]}\""
  # The greeter submits an empty password only to start fingerprint login in
  # greetd's own PAM stack; without one there it could only skip the password
  # the keyring needs. Fingerprint login for another service, such as sudo,
  # says nothing about the login screen.
  GREETER_EMPTY=false
  if pam_auth_uses_fprintd greetd; then
    GREETER_EMPTY=true
  fi
  PLAN_GREETER=0
  [[ "$(toml_get session default <<<"$current")" == "$GREETER_SESSION" ]] || PLAN_GREETER=1
  [[ "$(toml_get auth allow_empty_password <<<"$current")" == "$GREETER_EMPTY" ]] || PLAN_GREETER=1
  GREETER_CURRENT="$current"

  PLAN_HIDE_SESSION=0
  if [[ -e "$HALLOW_SYSROOT$HALLOW_PLAIN_SESSION" ]]; then
    PLAN_HIDE_SESSION=1
  fi

  local name
  missing_names ufw ufw-extras
  PLAN_UFW=()
  for name in ufw-extras ufw; do
    [[ " ${MISSING[*]} " == *" $name "* ]] || PLAN_UFW+=("$name")
  done

  local user entry
  user="$(id -un)"
  entry="$(getent passwd "$user")" || die "getent found no entry for $user in the user database."
  PLAN_SHELL=0
  [[ "${entry##*:}" == /usr/bin/zsh ]] || PLAN_SHELL=1

  PLAN_DEFAULTS=()
  [[ "$(xdg-settings get default-web-browser)" == zen.desktop ]] || PLAN_DEFAULTS+=(browser)
  [[ "$(xdg-mime query default inode/directory)" == dev.noctalia.luciole.desktop ]] ||
    PLAN_DEFAULTS+=("file manager")
}

# check_no_autologin: your login password unlocks the keyring, so greetd must
# ask for one.
check_no_autologin() {
  local file="$HALLOW_SYSROOT$HALLOW_GREETD"
  [[ -e "$file" ]] || return 0
  if grep -qE '^[[:space:]]*\[initial_session\]' -- "$file"; then
    die "greetd signs you in automatically, so there is no password to unlock the keyring with." \
      "Remove the [initial_session] section from $HALLOW_GREETD, then run ./install again."
  fi
}

apply_edition() {
  if ((PLAN_HIDE_SESSION)); then
    say "Removing $HALLOW_PLAIN_SESSION, the plain Hyprland session"
    sudo rm -f -- "$HALLOW_SYSROOT$HALLOW_PLAIN_SESSION"
  fi

  if ((PLAN_GREETER)); then
    say "Setting the login screen's default session to $GREETER_SESSION"
    local next
    next="$(toml_set session default "$GREETER_SESSION" <<<"$GREETER_CURRENT" |
      toml_set auth allow_empty_password "$GREETER_EMPTY")" ||
      die "awk failed rewriting $HALLOW_GREETER."
    # tee keeps the file's owner and mode, which only the greeter may read.
    printf '%s\n' "$next" | sudo tee -- "$HALLOW_SYSROOT$HALLOW_GREETER" >/dev/null
  fi

  if ((${#PLAN_UFW[@]} > 0)); then
    if [[ " ${PLAN_UFW[*]} " == *" ufw "* ]]; then
      say "Stopping ufw, which owns the whole ruleset beside Hallow's firewall"
      sudo systemctl disable --now -- ufw.service
    fi
    say "Removing ${PLAN_UFW[*]}"
    sudo pacman -Rns --noconfirm -- "${PLAN_UFW[@]}"
  fi

  if ((PLAN_SHELL)); then
    say "Making zsh your login shell"
    sudo chsh -s /usr/bin/zsh "$(id -un)"
  fi

  local app
  for app in "${PLAN_DEFAULTS[@]}"; do
    case "$app" in
    browser)
      say "Making Zen your default browser"
      xdg-settings set default-web-browser zen.desktop
      ;;
    "file manager")
      say "Making Luciole your default file manager"
      xdg-mime default dev.noctalia.luciole.desktop inode/directory
      ;;
    esac
  done
}
