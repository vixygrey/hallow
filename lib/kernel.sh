# Hallow's line on the kernel command line. Sourced by ./install.
#
# limine-entry-tool reads the kernel command line only from
# /etc/default/limine, where Ryoku rewrites just its own "quiet splash" line.
# Hallow keeps one line of its own there, marked at its end, and rebuilds the
# boot entries with limine-mkinitcpio when the line changes, as Ryoku does.

HALLOW_LIMINE_DEFAULTS="/etc/default/limine"
HALLOW_CMDLINE_MARK="# hallow: ./install manages this line"

# The kernel's hardening parameters (the host-hardening decision).
HALLOW_CMDLINE=(slab_nomerge init_on_alloc=1 init_on_free=1 page_alloc.shuffle=1 vsyscall=none)

# cmdline_line: print Hallow's line: the hardening parameters, then, for a host
# that sets HALLOW_GTT_GIB, how much RAM the GPU may map (its GTT limit), as the
# TTM limits, which count 4 KiB pages, 262144 to a GiB. amdgpu.gttsize is
# deprecated in their favour.
cmdline_line() {
  local params=("${HALLOW_CMDLINE[@]}")
  if [[ -n "${HALLOW_GTT_GIB:-}" ]]; then
    local pages=$((HALLOW_GTT_GIB * 262144))
    params+=("ttm.pages_limit=$pages" "ttm.page_pool_size=$pages")
  fi
  printf 'KERNEL_CMDLINE[default]+=" %s" %s\n' "${params[*]}" "$HALLOW_CMDLINE_MARK"
}

# plan_cmdline: set PLAN_CMDLINE to 1 unless /etc/default/limine holds exactly
# Hallow's line, once.
plan_cmdline() {
  local file="$HALLOW_SYSROOT$HALLOW_LIMINE_DEFAULTS"
  [[ -r "$file" ]] ||
    die "cannot read $HALLOW_LIMINE_DEFAULTS, where Ryoku's Limine boot menu takes the kernel command line." \
      "Hallow expects the boot setup Ryoku's CachyOS ISO installs."
  local want ours status=0
  want="$(cmdline_line)"
  # grep exits 1 when no line has the mark; only 2 is a failure.
  ours="$(grep -F -- "$HALLOW_CMDLINE_MARK" "$file")" || status=$?
  ((status <= 1)) || die "grep failed (exit $status) reading $HALLOW_LIMINE_DEFAULTS."
  PLAN_CMDLINE=0
  [[ "$ours" == "$want" ]] || PLAN_CMDLINE=1
}

apply_cmdline() {
  local file="$HALLOW_SYSROOT$HALLOW_LIMINE_DEFAULTS" next
  say "Setting Hallow's kernel command line in $HALLOW_LIMINE_DEFAULTS"
  local status=0
  next="$(mktemp)"
  # grep exits 1 when it keeps no lines; only 2 is a failure.
  grep -vF -- "$HALLOW_CMDLINE_MARK" "$file" >"$next" || status=$?
  ((status <= 1)) || die "grep failed (exit $status) reading $HALLOW_LIMINE_DEFAULTS."
  cmdline_line >>"$next"
  sudo install -m 0644 -- "$next" "$file"
  rm -f -- "$next"
  say "Rebuilding the boot entries with limine-mkinitcpio"
  sudo limine-mkinitcpio
}
