# The files Hallow places outside your home, and the reloads they need.
# Sourced by ./install.
#
# system/ holds a folder for every host (base) and one for each circle that
# needs files of its own, and each mirrors the root of the file system:
# system/base/etc/sysctl.d/99-hallow.conf is placed at
# /etc/sysctl.d/99-hallow.conf on every host. A file is written only when its
# content or its executable bit differs, root-owned, and /var/lib/hallow/manifest
# records every file placed, so a later run removes one that Hallow no longer
# ships, or that a host's circles no longer include.

# The root the files are placed under. Tests point it at a scratch folder; on a
# machine it is always the real root.
HALLOW_SYSROOT="${HALLOW_SYSROOT:-}"
HALLOW_MANIFEST="/var/lib/hallow/manifest"

# circle_units CIRCLE: set UNITS to the units a folder of system/ needs enabled.
circle_units() {
  case "$1" in
  base) UNITS=(hallow-firewall.service) ;;
  # The daemon starts when the scan first connects, once freshclam has fetched
  # its signatures; the scan's timer is yours.
  # Docker starts when something first uses its socket, never at boot.
  developer) UNITS=(docker.socket) ;;
  security) UNITS=(clamav-daemon.socket clamav-freshclam.service "hallow-clamdscan@$(id -un).timer") ;;
  *) UNITS=() ;;
  esac
}

# circle_caps CIRCLE: set CAPS to "FILE CAPABILITY" for each program a folder of
# system/ gives a capability, which a pacman hook there keeps after upgrades.
circle_caps() {
  case "$1" in
  other) CAPS=("/usr/bin/trip cap_net_raw=p") ;;
  *) CAPS=() ;;
  esac
}

# system_folders: set FOLDERS to the folders of system/ this host places: base,
# then each of its circles that has one.
system_folders() {
  local circle
  FOLDERS=(base)
  for circle in "${HALLOW_CIRCLES[@]}"; do
    if [[ -d "$HALLOW_ROOT/system/$circle" ]]; then
      FOLDERS+=("$circle")
    fi
  done
}

# shipped_files: set SHIPPED to the path each file this host places is placed
# at, sorted, and SOURCE[path] to the repository's file. A link in system/
# places the file it points at. Two folders placing the same path stop the
# install.
shipped_files() {
  local folder listing path
  declare -gA SOURCE=()
  system_folders
  for folder in "${FOLDERS[@]}"; do
    listing="$(cd -- "$HALLOW_ROOT/system/$folder" && find . \( -type f -o -type l \) | sed 's|^\.||')"
    while IFS= read -r path; do
      [[ -n "$path" ]] || continue
      if [[ -n "${SOURCE[$path]:-}" ]]; then
        local first="${SOURCE[$path]#"$HALLOW_ROOT/system/"}"
        die "system/$folder and system/${first%%/*} both place $path."
      fi
      SOURCE[$path]="$HALLOW_ROOT/system/$folder$path"
    done <<<"$listing"
  done
  listing="$(printf '%s\n' "${!SOURCE[@]}" | LC_ALL=C sort)"
  mapfile -t SHIPPED <<<"$listing"
}

# same_file SOURCE TARGET: true when TARGET has SOURCE's content and executable
# bit.
same_file() {
  cmp -s -- "$1" "$2" || return 1
  if [[ -x "$1" ]]; then [[ -x "$2" ]]; else [[ ! -x "$2" ]]; fi
}

# plan_system: set PLAN_WRITE to the files under system/ that are missing or
# differ, PLAN_REMOVE to the files the manifest lists that system/ no longer
# has, PLAN_MANIFEST to 1 when the manifest doesn't list exactly what system/
# ships, and PLAN_ENABLE to the units that aren't enabled.
plan_system() {
  PLAN_WRITE=()
  PLAN_REMOVE=()
  PLAN_ENABLE=()
  PLAN_MANIFEST=0
  PLAN_CAPS=()

  local shipped=() path
  shipped_files
  shipped=("${SHIPPED[@]}")
  for path in "${shipped[@]}"; do
    same_file "${SOURCE[$path]}" "$HALLOW_SYSROOT$path" || PLAN_WRITE+=("$path")
  done

  MANIFEST=()
  if [[ -e "$HALLOW_SYSROOT$HALLOW_MANIFEST" ]]; then
    local placed=" ${shipped[*]} "
    read_manifest
    for path in "${MANIFEST[@]}"; do
      [[ "$placed" == *" $path "* ]] || PLAN_REMOVE+=("$path")
    done
  fi
  [[ "${MANIFEST[*]}" == "${shipped[*]}" ]] || PLAN_MANIFEST=1

  local folder unit
  for folder in "${FOLDERS[@]}"; do
    circle_units "$folder"
    for unit in "${UNITS[@]}"; do
      systemctl is-enabled --quiet -- "$unit" 2>/dev/null || PLAN_ENABLE+=("$unit")
    done
  done

  # A program not installed yet has no capability, so it's planned and granted
  # once the packages are in.
  local cap
  for folder in "${FOLDERS[@]}"; do
    circle_caps "$folder"
    for cap in "${CAPS[@]}"; do
      [[ "$(getcap -- "${cap%% *}" 2>/dev/null)" == "$cap" ]] || PLAN_CAPS+=("$cap")
    done
  done
}

# read_manifest: set MANIFEST to the paths the manifest lists, and stop at a
# line that isn't an absolute path.
read_manifest() {
  local file="$HALLOW_SYSROOT$HALLOW_MANIFEST" line number=0
  MANIFEST=()
  while IFS= read -r line || [[ -n "$line" ]]; do
    number=$((number + 1))
    [[ -n "$line" ]] || continue
    [[ "$line" == /* && "$line" != *..* ]] ||
      die "$file:$number: '$line' is not a path Hallow placed."
    MANIFEST+=("$line")
  done <"$file"
}

apply_system() {
  local path mode changed=()
  for path in "${PLAN_WRITE[@]}"; do
    say "Writing $path"
    mode=0644
    if [[ -x "${SOURCE[$path]}" ]]; then mode=0755; fi
    sudo install -D -m "$mode" -- "${SOURCE[$path]}" "$HALLOW_SYSROOT$path"
    changed+=("$path")
  done
  for path in "${PLAN_REMOVE[@]}"; do
    say "Removing $path, which Hallow no longer ships"
    sudo rm -f -- "$HALLOW_SYSROOT$path"
    changed+=("$path")
  done

  if ((PLAN_MANIFEST)); then
    local manifest
    manifest="$(mktemp)"
    shipped_files
    printf '%s\n' "${SHIPPED[@]}" >"$manifest"
    sudo install -D -m 0644 -- "$manifest" "$HALLOW_SYSROOT$HALLOW_MANIFEST"
    rm -f -- "$manifest"
  fi

  reload_for "${changed[@]}"

  local unit
  for unit in "${PLAN_ENABLE[@]}"; do
    say "Enabling and starting $unit"
    sudo systemctl enable --now -- "$unit"
  done

  local cap
  for cap in "${PLAN_CAPS[@]}"; do
    say "Giving ${cap%% *} ${cap#* }"
    sudo setcap "${cap#* }" "${cap%% *}"
  done
}

# reload_for PATH...: run the reload each changed or removed path needs, once.
reload_for() {
  local units=0 user_units=0 sysctl=0 journald=0 firewall=0 path
  for path in "$@"; do
    case "$path" in
    /etc/systemd/system/hallow-firewall.service)
      units=1
      firewall=1
      ;;
    /etc/hallow/firewall.nft) firewall=1 ;;
    /etc/systemd/system/*) units=1 ;;
    /etc/systemd/user/*) user_units=1 ;;
    /etc/sysctl.d/*) sysctl=1 ;;
    /etc/systemd/journald.conf.d/*) journald=1 ;;
    # systemd-coredump reads its settings at each crash, so nothing reloads.
    /etc/systemd/coredump.conf.d/*) ;;
    # Commands run afresh each time.
    /usr/local/bin/* | /usr/local/lib/hallow/*) ;;
    # pacman reads its hooks at each transaction; Podman reads its networks
    # when a container starts.
    /etc/pacman.d/hooks/* | /etc/containers/networks/*) ;;
    # The login screen and uwsm read the session entries at each login.
    /usr/local/share/wayland-sessions/*) ;;
    # Each coding agent reads its managed settings when it starts.
    /etc/claude-code/* | /etc/codex/* | /etc/github-copilot/*) ;;
    *) die "Hallow doesn't know what reloads after $path changes." ;;
    esac
  done
  if ((units)); then
    sudo systemctl daemon-reload
  fi
  # Your own user manager reads the user units; another user's reads them at
  # their next login.
  if ((user_units)); then
    systemctl --user daemon-reload
  fi
  if ((sysctl)); then
    say "Applying the sysctl settings"
    sudo sysctl --system >/dev/null
  fi
  if ((journald)); then
    say "Restarting journald"
    sudo systemctl restart systemd-journald.service
  fi
  if ((firewall)) && systemctl is-active --quiet hallow-firewall.service; then
    say "Reloading the firewall"
    sudo systemctl reload hallow-firewall.service
  fi
}
