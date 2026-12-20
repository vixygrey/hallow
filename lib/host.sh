# Which host this machine is, and what that host turns on. Sourced by ./install.

# resolve_host NAME: set HALLOW_HOST to NAME, or to this machine's hostname when
# NAME is empty, and stop unless hosts/<host>.conf exists.
resolve_host() {
  local host="${1:-$(uname -n)}"
  [[ "$host" =~ ^[a-z0-9][a-z0-9-]*$ ]] || die "'$host' is not a host name Hallow uses."
  if [[ ! -f "$HALLOW_ROOT/hosts/$host.conf" ]]; then
    local known=() conf
    for conf in "$HALLOW_ROOT"/hosts/*.conf; do
      known+=("$(basename -- "$conf" .conf)")
    done
    die "Hallow has no host named '$host'." \
      "Its hosts are: ${known[*]}" \
      "Set this machine's hostname to one of them, or pass --host NAME."
  fi
  HALLOW_HOST="$host"
}

# load_host: read hosts/$HALLOW_HOST.conf into HALLOW_CIRCLES and
# HALLOW_GTT_GIB, and stop unless every circle it names has a package list.
load_host() {
  HALLOW_CIRCLES=()
  HALLOW_GTT_GIB=""
  # shellcheck source=/dev/null
  . "$HALLOW_ROOT/hosts/$HALLOW_HOST.conf"
  ((${#HALLOW_CIRCLES[@]} > 0)) || die "hosts/$HALLOW_HOST.conf turns on no circles."
  [[ -z "$HALLOW_GTT_GIB" || "$HALLOW_GTT_GIB" =~ ^[1-9][0-9]*$ ]] ||
    die "hosts/$HALLOW_HOST.conf sets HALLOW_GTT_GIB to '$HALLOW_GTT_GIB', which isn't a whole number of GiB."
  local circle
  for circle in "${HALLOW_CIRCLES[@]}"; do
    [[ -f "$HALLOW_ROOT/packages/$circle.txt" ]] ||
      die "hosts/$HALLOW_HOST.conf turns on circle '$circle', which has no packages/$circle.txt."
  done
}
