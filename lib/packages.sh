# The packages a host needs, and installing the missing ones. Sourced by ./install.

# plan_packages: set PLAN_PACKAGES to the packages from packages/base.txt and
# each of the host's circles that this machine doesn't have yet.
plan_packages() {
  local wanted=() seen=" " name list
  for list in base "${HALLOW_CIRCLES[@]}"; do
    while IFS= read -r name; do
      if [[ "$seen" != *" $name "* ]]; then
        wanted+=("$name")
        seen+="$name "
      fi
    done < <(read_list "$HALLOW_ROOT/packages/$list.txt")
  done

  # pacman -T prints each name nothing installed provides, and exits 127 when
  # there is at least one.
  local missing status=0
  missing="$(pacman -T -- "${wanted[@]}")" || status=$?
  case "$status" in
  0) PLAN_PACKAGES=() ;;
  127) mapfile -t PLAN_PACKAGES <<<"$missing" ;;
  *) die "pacman -T failed (exit $status) while checking which packages are installed." ;;
  esac
}

apply_packages() {
  say "Installing ${#PLAN_PACKAGES[@]} packages with pacman."
  sudo pacman -S --needed --noconfirm -- "${PLAN_PACKAGES[@]}"
}
