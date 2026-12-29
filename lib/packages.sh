# The packages a host needs, and installing the missing ones. Sourced by ./install.
#
# Each circle draws packages from three kinds of list, in the order the
# package-sources decision prefers them:
#   packages/<circle>.txt            the official Arch and CachyOS repositories
#   packages/pkgbuilds/<circle>.txt  Hallow's own packages, built from pkgbuilds/<name>
#   packages/aur/<circle>.txt        the AUR, by name
# Only the repository list is required; base has nothing but a repository list.

# wanted_names KIND: set WANTED to every name the KIND lists (repo, pkgbuilds or
# aur) of base and the host's circles name, each once, in list order.
wanted_names() {
  local kind="$1" seen=" " list file name
  WANTED=()
  for list in base "${HALLOW_CIRCLES[@]}"; do
    case "$kind" in
    repo) file="$HALLOW_ROOT/packages/$list.txt" ;;
    *)
      file="$HALLOW_ROOT/packages/$kind/$list.txt"
      [[ -e "$file" ]] || continue
      ;;
    esac
    read_list "$file"
    for name in "${LIST[@]}"; do
      if [[ "$seen" != *" $name "* ]]; then
        WANTED+=("$name")
        seen+="$name "
      fi
    done
  done
}

# missing_names NAME...: set MISSING to each NAME nothing installed provides.
missing_names() {
  MISSING=()
  (($#)) || return 0
  # pacman -T prints each name nothing installed provides, and exits 127 when
  # there is at least one.
  local missing status=0
  missing="$(pacman -T -- "$@")" || status=$?
  case "$status" in
  0) ;;
  127) mapfile -t MISSING <<<"$missing" ;;
  *) die "pacman -T failed (exit $status) while checking which packages are installed." ;;
  esac
}

# pkgbuild_version NAME: print the version pkgbuilds/NAME/PKGBUILD builds, as
# pacman -Q shows it, and stop unless that PKGBUILD builds a package named NAME.
pkgbuild_version() {
  local name="$1" pkgbuild="$HALLOW_ROOT/pkgbuilds/$1/PKGBUILD"
  [[ -f "$pkgbuild" ]] || die "a pkgbuilds list names '$name', but pkgbuilds/$name/PKGBUILD doesn't exist."
  local found
  found="$(
    pkgname="" pkgver="" pkgrel="" epoch=""
    # shellcheck source=/dev/null
    . "$pkgbuild"
    printf '%s %s\n' "$pkgname" "${epoch:+$epoch:}$pkgver-$pkgrel"
  )"
  [[ "${found%% *}" == "$name" ]] ||
    die "pkgbuilds/$name/PKGBUILD builds '${found%% *}', not '$name'."
  printf '%s\n' "${found#* }"
}

# plan_packages: set PLAN_PACKAGES, PLAN_PKGBUILDS and PLAN_AUR to what this
# machine lacks. A package from pkgbuilds/ is planned too when the installed
# version isn't the one its PKGBUILD builds, so moving a pin rebuilds it.
plan_packages() {
  wanted_names repo
  local repo_wanted=" ${WANTED[*]} "
  missing_names "${WANTED[@]}"
  PLAN_PACKAGES=("${MISSING[@]}")

  # rustup conflicts with the rust package, and pacman refuses to swap them
  # under --noconfirm, so the swap is its own step. rustup also needs a default
  # toolchain before it, or an AUR build that uses cargo, can compile anything.
  PLAN_REPLACE_RUST=0
  PLAN_RUST_DEFAULT=0
  if [[ "$repo_wanted" == *" rustup "* ]]; then
    if [[ " ${PLAN_PACKAGES[*]} " == *" rustup "* ]]; then
      missing_names rust
      if ((${#MISSING[@]} == 0)); then
        PLAN_REPLACE_RUST=1
        local others=() name
        for name in "${PLAN_PACKAGES[@]}"; do
          [[ "$name" == rustup ]] || others+=("$name")
        done
        PLAN_PACKAGES=("${others[@]}")
      fi
      PLAN_RUST_DEFAULT=1
    elif ! rustup default >/dev/null 2>&1; then
      PLAN_RUST_DEFAULT=1
    fi
  fi

  PLAN_PKGBUILDS=()
  wanted_names pkgbuilds
  if ((${#WANTED[@]} > 0)); then
    # pacman -Q with no names lists every installed package and its version.
    local installed name version want
    local -A have=()
    installed="$(pacman -Q)" || die "pacman -Q failed while listing the installed packages."
    while IFS=' ' read -r name version; do
      [[ -n "$name" ]] || continue
      have["$name"]="$version"
    done <<<"$installed"
    for name in "${WANTED[@]}"; do
      want="$(pkgbuild_version "$name")"
      [[ "${have[$name]:-}" == "$want" ]] || PLAN_PKGBUILDS+=("$name")
    done
  fi

  wanted_names aur
  missing_names "${WANTED[@]}"
  PLAN_AUR=("${MISSING[@]}")
  if ((${#PLAN_AUR[@]} > 0)); then
    need yay "It is in CachyOS's repositories and base's list: sudo pacman -S yay"
  fi
}

apply_packages() {
  # Download rustup first, so rust is gone only for as long as installing a
  # package already on disk takes.
  if ((PLAN_REPLACE_RUST)); then
    say "Replacing rust with rustup."
    sudo pacman -Sw --noconfirm -- rustup
    sudo pacman -Rdd --noconfirm -- rust
    sudo pacman -S --noconfirm -- rustup ||
      die "rust was removed, but installing rustup failed." \
        "Put rust back with: sudo pacman -S rust"
  fi

  if ((${#PLAN_PACKAGES[@]} > 0)); then
    say "Installing ${#PLAN_PACKAGES[@]} packages with pacman."
    sudo pacman -S --needed --noconfirm -- "${PLAN_PACKAGES[@]}"
  fi

  if ((PLAN_RUST_DEFAULT)); then
    say "Setting rustup's default toolchain to stable."
    rustup default stable
  fi

  # makepkg builds as you, checks every source against its sha256, and asks
  # sudo only to install the dependencies and the package it built.
  local name build
  for name in "${PLAN_PKGBUILDS[@]}"; do
    say "Building $name from pkgbuilds/$name with makepkg."
    build="$(mktemp -d)"
    cp -R -- "$HALLOW_ROOT/pkgbuilds/$name/." "$build/"
    (cd -- "$build" && makepkg --syncdeps --install --noconfirm --clean)
    rm -rf -- "$build"
  done

  if ((${#PLAN_AUR[@]} > 0)); then
    say "Installing ${#PLAN_AUR[@]} packages from the AUR with yay."
    yay -S --aur --needed --noconfirm -- "${PLAN_AUR[@]}"
  fi
}
