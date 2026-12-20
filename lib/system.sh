# The files Hallow places outside your home, and the reloads they need.
# Sourced by ./install.
#
# system/ mirrors the root of the file system: system/etc/sysctl.d/99-hallow.conf
# is placed at /etc/sysctl.d/99-hallow.conf. Each file is written only when its
# content differs, and /var/lib/hallow/manifest records every file placed, so a
# later run removes one that Hallow no longer ships.

# The root the files are placed under. Tests point it at a scratch folder; on a
# machine it is always the real root.
HALLOW_SYSROOT="${HALLOW_SYSROOT:-}"
HALLOW_MANIFEST="/var/lib/hallow/manifest"

# The units Hallow ships that must be enabled.
HALLOW_UNITS=(hallow-firewall.service)

# shipped_files: set SHIPPED to the path each file under system/ is placed at,
# sorted.
shipped_files() {
  local listing
  listing="$(cd -- "$HALLOW_ROOT/system" && find . -type f | sed 's|^\.||' | LC_ALL=C sort)"
  mapfile -t SHIPPED <<<"$listing"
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

  local shipped=() path
  shipped_files
  shipped=("${SHIPPED[@]}")
  for path in "${shipped[@]}"; do
    cmp -s -- "$HALLOW_ROOT/system$path" "$HALLOW_SYSROOT$path" || PLAN_WRITE+=("$path")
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

  local unit
  for unit in "${HALLOW_UNITS[@]}"; do
    systemctl is-enabled --quiet -- "$unit" 2>/dev/null || PLAN_ENABLE+=("$unit")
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
  local path changed=()
  for path in "${PLAN_WRITE[@]}"; do
    say "Writing $path"
    sudo install -D -m 0644 -- "$HALLOW_ROOT/system$path" "$HALLOW_SYSROOT$path"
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
}

# reload_for PATH...: run the reload each changed or removed path needs, once.
reload_for() {
  local units=0 sysctl=0 journald=0 firewall=0 path
  for path in "$@"; do
    case "$path" in
    /etc/systemd/system/hallow-firewall.service)
      units=1
      firewall=1
      ;;
    /etc/hallow/firewall.nft) firewall=1 ;;
    /etc/sysctl.d/*) sysctl=1 ;;
    /etc/systemd/journald.conf.d/*) journald=1 ;;
    # systemd-coredump reads its settings at each crash, so nothing reloads.
    /etc/systemd/coredump.conf.d/*) ;;
    *) die "Hallow doesn't know what reloads after $path changes." ;;
    esac
  done
  if ((units)); then
    sudo systemctl daemon-reload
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
