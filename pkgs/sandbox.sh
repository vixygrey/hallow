# sandbox: run a command in bubblewrap, seeing only the project, a home kept
# for that project, and a read-only allowlist of the settings and tools it needs
# (ADR-0010, ADR-0013).
#
#   sandbox [--with PATH]... COMMAND [ARGS...]
#   sandbox --check
#
# --with PATH adds PATH, under your home, read-write; only the omp wrapper uses
# it, for ~/.omp. --check reports what the sandbox hides, and exits 1 if
# anything it should hide is visible.
set -euo pipefail

die() {
  printf 'sandbox: %s\n' "$1" >&2
  exit 2
}

home="${HOME:?sandbox needs HOME}"
homes="${XDG_DATA_HOME:-$home/.local/share}/sandbox/homes"

with=()
check=0
while (($# > 0)); do
  case "$1" in
  --with)
    (($# >= 2)) || die "--with needs a path under your home, such as .omp"
    case "$2" in
    /* | *..*) die "--with takes a path under your home, such as .omp, not $2" ;;
    esac
    with+=("$2")
    shift 2
    ;;
  --check)
    check=1
    shift
    ;;
  --)
    shift
    break
    ;;
  -*) die "unknown option $1; usage: sandbox [--with PATH]... COMMAND [ARGS...], or sandbox --check" ;;
  *) break ;;
  esac
done
if ((check == 0 && $# == 0)); then
  die "usage: sandbox [--with PATH]... COMMAND [ARGS...], or sandbox --check"
fi

# The project: the git repository holding the current directory, or the
# current directory outside one. Never your whole home, nor a folder holding it,
# nor one that overlaps the sandbox's homes, which would show one project's
# home to another.
here="$(pwd -P)"
project="$(git rev-parse --show-toplevel 2>/dev/null || printf '%s\n' "$here")"
# A repository's own configuration can name any folder as its work tree.
case "$here/" in
"$project"/*) ;;
*) die "won't sandbox $project: this repository names it as its work tree, but it doesn't hold $here" ;;
esac
case "$home/" in
"$project"/*) die "won't sandbox $project: it holds your home; cd into a project first" ;;
esac
overlaps() {
  [[ "$1/" == "$project"/* || "$project/" == "$1"/* ]]
}
if overlaps "$homes"; then
  die "won't sandbox $project: it overlaps $homes, where every project's sandbox home is"
fi

# Each project has its own home, named for its folder and a hash of its path
# (ADR-0013), so one project's caches never reach another's.
hash="$(printf '%s' "$project" | sha256sum)"
name="${project##*/}"
key="${name:0:64}-${hash:0:16}"
own_home="$homes/$key"
mkdir -p "$own_home"

args=(
  --die-with-parent
  --unshare-user
  --unshare-pid
  --unshare-ipc
  --unshare-uts
  --unshare-cgroup-try
  --proc /proc
  --dev /dev
  --tmpfs /tmp
  --ro-bind /nix/store /nix/store
  --ro-bind /etc /etc
  --ro-bind /run/current-system /run/current-system
  # /bin/sh and /usr/bin/env, which scripts' first lines name, and /sys, which
  # build tools read to count CPUs. None of them holds anything of yours.
  --ro-bind /bin /bin
  --ro-bind /usr /usr
  --ro-bind /sys /sys
  --ro-bind-try /lib64 /lib64
  # Name lookups and DNS, as the host resolves them.
  --ro-bind-try /run/nscd /run/nscd
  --ro-bind-try /run/systemd/resolve /run/systemd/resolve
  --bind "$own_home" "$home"
  --bind "$project" "$project"
  --chdir "$here"
  --setenv HOME "$home"
  --unsetenv SSH_AUTH_SOCK
  --unsetenv DBUS_SESSION_BUS_ADDRESS
  --unsetenv XDG_RUNTIME_DIR
  --unsetenv HERDR_SOCKET_PATH
)

# Read-only, from your home: settings and the tools mise, rustup, pnpm and uv
# installed. Nothing here holds a key or a token.
readonly_paths=(
  .gitconfig
  .config/git
  .config/mise
  .config/pnpm
  .config/uv
  .local/share/mise
  .local/share/pnpm
  .local/bin
  .rustup
)
for path in "${readonly_paths[@]}"; do
  args+=(--ro-bind-try "$home/$path" "$home/$path")
done
for path in "${with[@]}"; do
  [[ -e "$home/$path" ]] || die "--with $path: $home/$path doesn't exist"
  args+=(--bind "$home/$path" "$home/$path")
done

if ((check == 0)); then
  exec bwrap "${args[@]}" -- "$@"
fi

# --check: everything the sandbox must hide, whether it exists outside, and
# whether it's visible inside.
runtime="${XDG_RUNTIME_DIR:-/run/user/$(id -u)}"
secrets=(
  "$home/.ssh"
  "$home/.aws"
  "$home/.zen"
  "$home/.mozilla"
  "$home/.config/chromium"
  "$home/.config/gh"
  "$home/.npmrc"
  "$home/.cargo/credentials.toml"
  "$runtime/bus"
  "$runtime/gcr/ssh"
  "$runtime/keyring"
)
if [[ -n "${HERDR_SOCKET_PATH:-}" ]]; then
  secrets+=("$HERDR_SOCKET_PATH")
fi

visible=0
for path in "${secrets[@]}"; do
  if [[ -e "$path" ]]; then outside="exists outside"; else outside="doesn't exist outside, so this proves nothing"; fi
  if bwrap "${args[@]}" -- test -e "$path"; then
    printf 'VISIBLE  %s (%s)\n' "$path" "$outside"
    visible=1
  else
    printf 'hidden   %s (%s)\n' "$path" "$outside"
  fi
done
if ((visible == 1)); then
  printf 'sandbox: something it should hide is visible\n' >&2
  exit 1
fi
printf 'sandbox: everything it should hide is hidden\n'
