# Hallow's line on the kernel command line. Sourced by ./install.
#
# limine-entry-tool reads the kernel command line only from
# /etc/default/limine, where CachyOS's installer writes the machine's own line.
# Hallow keeps one line of its own there, after a comment line that marks it,
# and rebuilds the boot entries with limine-mkinitcpio when the line changes.
#
# The mark can't share the line: limine-entry-tool reads no comment at the end
# of a line, so it would copy the comment onto the kernel command line, before
# the parameters already set, and the initramfs stops reading the command line
# at the first word that starts with "#", root= among those it would miss (#357).

HALLOW_LIMINE_DEFAULTS="/etc/default/limine"
HALLOW_CMDLINE_MARK="# hallow: ./install manages the next line"

# The kernel's hardening parameters (the host-hardening decision).
HALLOW_CMDLINE=(slab_nomerge init_on_alloc=1 init_on_free=1 page_alloc.shuffle=1 vsyscall=none)

# cmdline_line: print the mark, then Hallow's line: the hardening parameters,
# in the quotes limine-entry-tool strips, as CachyOS's own line is. For a host
# that sets HALLOW_GTT_GIB, how much RAM the GPU may map (its GTT limit), as the
# TTM limits, which count 4 KiB pages, 262144 to a GiB. amdgpu.gttsize is
# deprecated in their favour.
cmdline_line() {
  local params=("${HALLOW_CMDLINE[@]}")
  if [[ -n "${HALLOW_GTT_GIB:-}" ]]; then
    local pages=$((HALLOW_GTT_GIB * 262144))
    params+=("ttm.pages_limit=$pages" "ttm.page_pool_size=$pages")
  fi
  printf '%s\nKERNEL_CMDLINE[default]+=" %s"\n' "$HALLOW_CMDLINE_MARK" "${params[*]}"
}

# plan_cmdline: set PLAN_CMDLINE to 1 unless /etc/default/limine holds exactly
# Hallow's mark and line, once.
plan_cmdline() {
  local file="$HALLOW_SYSROOT$HALLOW_LIMINE_DEFAULTS"
  [[ -r "$file" ]] ||
    die "cannot read $HALLOW_LIMINE_DEFAULTS, where the Limine boot menu takes the kernel command line." \
      "Hallow expects Limine, the bootloader CachyOS's installer offers: reinstall choosing Limine at the bootloader step."
  local want ours status=0
  want="$(cmdline_line)"
  # Each mark, with the kernel command line after it. A line after a mark that
  # sets no kernel command line isn't Hallow's: it is left out here, and left in
  # place by apply_cmdline.
  ours="$(awk -v mark="$HALLOW_CMDLINE_MARK" '
    after && /^KERNEL_CMDLINE\[/ { print }
    { after = 0 }
    $0 == mark { print; after = 1 }
  ' "$file")" || status=$?
  ((status == 0)) || die "awk failed (exit $status) reading $HALLOW_LIMINE_DEFAULTS."
  PLAN_CMDLINE=0
  [[ "$ours" == "$want" ]] || PLAN_CMDLINE=1
}

apply_cmdline() {
  local file="$HALLOW_SYSROOT$HALLOW_LIMINE_DEFAULTS" next
  say "Setting Hallow's kernel command line in $HALLOW_LIMINE_DEFAULTS"
  next="$(mktemp)"
  # Every line plan_cmdline compared goes, and the rest stays.
  awk -v mark="$HALLOW_CMDLINE_MARK" '
    after && /^KERNEL_CMDLINE\[/ { after = 0; next }
    { after = 0 }
    $0 == mark { after = 1; next }
    { print }
  ' "$file" >"$next" || die "awk failed reading $HALLOW_LIMINE_DEFAULTS."
  cmdline_line >>"$next"
  sudo install -m 0644 -- "$next" "$file"
  rm -f -- "$next"
  say "Rebuilding the boot entries with limine-mkinitcpio"
  sudo limine-mkinitcpio
}
