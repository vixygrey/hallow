# Checks that run before ./install plans anything. Sourced by ./install.

# The os-release file to read. Tests point it at a fixture; on a machine it is
# always /etc/os-release.
HALLOW_OS_RELEASE="${HALLOW_OS_RELEASE:-/etc/os-release}"

preflight() {
  [[ "$(id -u)" != 0 ]] ||
    die "run ./install as your own user, not as root." "It uses sudo for the steps that need it."

  [[ -r "$HALLOW_OS_RELEASE" ]] || die "cannot read $HALLOW_OS_RELEASE to tell which system this is."
  local os_id
  os_id="$(
    # shellcheck source=/dev/null
    . "$HALLOW_OS_RELEASE"
    printf '%s' "${ID:-}"
  )"
  [[ "$os_id" == cachyos ]] ||
    die "Hallow installs onto CachyOS, and this system is '${os_id:-unknown}'."

  need pacman "CachyOS always has pacman; this system is not set up as CachyOS expects."
  missing_names cachyos-hypr-noctalia
  ((${#MISSING[@]} == 0)) ||
    die "CachyOS's Hyprland and Noctalia edition is not installed (pacman has no cachyos-hypr-noctalia package)." \
      "Install the machine from the CachyOS ISO, choosing Hyprland at the desktop step and Limine as the bootloader, then run ./install."

  check_no_pending_updates
}

# Arch doesn't support partial upgrades, so ./install never installs on top of
# an out-of-date system, and never upgrades it either: that stays your choice.
check_no_pending_updates() {
  need checkupdates "It comes with pacman-contrib: sudo pacman -S pacman-contrib"
  local updates status=0
  updates="$(checkupdates 2>&1)" || status=$?
  case "$status" in
  2) ;;
  0)
    die "system updates are pending, and Hallow installs only onto an up-to-date system." \
      "Run sudo pacman -Syu, reboot if the kernel changed, then run ./install again." \
      "Pending:" "$updates"
    ;;
  *)
    die "checkupdates failed (exit $status), so ./install can't tell whether the system is up to date." "$updates"
    ;;
  esac
}
