#!/usr/bin/env bash
# sandbox: run a command in bubblewrap, seeing only the project, a home kept
# for that project, and a read-only allowlist of the settings and tools it needs
# (the sandbox decision).
#
#   sandbox [--socket PATH]... COMMAND [ARGS...]
#   sandbox --check
#
# --socket PATH shows one Unix socket of yours to this command.
# --check reports what the sandbox hides, and exits 1 if anything it should
# hide is visible.
#
# Files that decide which commands git runs are read-only inside, where a
# mount can make them so. The rest are recorded before the command starts and
# compared when it ends; sandbox names every difference and exits 1 (the sandbox decision).
set -euo pipefail
shopt -s nullglob

die() {
  printf 'sandbox: %s\n' "$1" >&2
  exit 2
}

home="${HOME:?sandbox needs HOME}"
homes="${XDG_DATA_HOME:-$home/.local/share}/sandbox/homes"
all_records="${XDG_STATE_HOME:-$home/.local/state}/hallow/sandbox"

usage="usage: sandbox [--socket PATH]... COMMAND [ARGS...], or sandbox --check"
sockets=()
check=0
while (($# > 0)); do
  case "$1" in
  --socket)
    (($# >= 2)) || die "--socket needs the path of a Unix socket"
    sockets+=("$2")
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
  -*) die "unknown option $1; $usage" ;;
  *) break ;;
  esac
done
if ((check == 0 && $# == 0)); then
  die "$usage"
fi

# The project: the git repository holding the current directory, or the
# current directory outside one. Never your whole home, nor a folder holding it,
# nor one that overlaps the sandbox's homes or records, which would show one
# project's home to another, or let a command change what it's compared with.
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
if overlaps "$all_records"; then
  die "won't sandbox $project: it overlaps $all_records, where sandbox keeps its records"
fi

# Each project has its own home, named for its folder and a hash of its path
# (the sandbox decision), so one project's caches never reach another's.
hash="$(printf '%s' "$project" | sha256sum)"
name="${project##*/}"
key="${name:0:64}-${hash:0:16}"
own_home="$homes/$key"
mkdir -p "$own_home"

# This run's folder: its record, its scratch files, and a lock held until it
# ends. A folder nobody holds the lock of belongs to a run that was killed.
records="$all_records/$key"
mkdir -p "$records"
exec {starting}>"$records/starting.lock"
flock "$starting"
run="$(mktemp -d "$records/run.XXXXXXXXXX")"
exec {running}>"$run/lock"
flock "$running"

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
  # The installed programs: NixOS's store and system profile, or, on CachyOS,
  # /usr, which /bin, /sbin, /lib and /lib64 link into. /opt, where some AUR
  # apps live, stays hidden.
  --ro-bind-try /nix/store /nix/store
  --ro-bind-try /run/current-system /run/current-system
  --ro-bind /etc /etc
  # /bin/sh and /usr/bin/env, which scripts' first lines name, and /sys, which
  # build tools read to count CPUs. None of them holds anything of yours.
  --ro-bind /bin /bin
  --ro-bind /usr /usr
  --ro-bind /sys /sys
  --ro-bind-try /sbin /sbin
  --ro-bind-try /lib /lib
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
  # OMP's global settings and instructions, one copy for every project. The rest
  # of ~/.omp, which holds its sign-ins, prompt history and transcripts, stays
  # hidden: OMP keeps those in the project's own sandbox home (the sandbox decision).
  .omp/agent/config.yml
  .omp/agent/models.yml
  .omp/agent/APPEND_SYSTEM.md
  .omp/agent/AGENTS.md
  .omp/agent/themes
  .omp/agent/skills
  .omp/agent/extensions
)
for path in "${readonly_paths[@]}"; do
  args+=(--ro-bind-try "$home/$path" "$home/$path")
done

# Everything the sandbox must hide: --check looks for each inside, and --socket
# refuses them.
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
  "$home/.omp/agent/agent.db"
  "$home/.omp/agent/history.db"
  "$home/.omp/agent/sessions"
  "$runtime/bus"
  "$runtime/gcr/ssh"
  "$runtime/keyring"
  "$runtime/briarcrypt"
)
for path in "${HERDR_SOCKET_PATH:-}" "${SSH_AUTH_SOCK:-}"; do
  if [[ -n "$path" ]]; then secrets+=("$path"); fi
done

# --socket: one Unix socket, checked by what it resolves to, so a link can't
# pass off a hidden one. Connecting gives the command all its server offers.
for socket in "${sockets[@]}"; do
  [[ -S "$socket" ]] || die "--socket $socket: not a socket"
  [[ -O "$socket" ]] || die "--socket $socket: not yours"
  real="$(realpath "$socket")"
  for path in "${secrets[@]}"; do
    [[ -e "$path" ]] || continue
    hidden="$(realpath "$path")"
    if [[ "$real" -ef "$hidden" || "$real" == "$hidden"/* ]]; then
      die "--socket $socket: the sandbox always hides $path"
    fi
  done
  args+=(--bind "$real" "$(realpath -s "$socket")")
done

# What git reads to decide which commands to run, as discover finds it.
git_folders=()   # a repository's own files: .git, a submodule's, a bare one
protected=()     # files shown read-only, and recorded
watched=()       # files and folders recorded by themselves
watched_trees=() # folders recorded with everything in them
declare -A configs_read=()

real_folder() {
  [[ -d "$1" && ! -L "$1" ]]
}

# scan FOLDER: find every repository in FOLDER, whatever it's called: git also
# takes any folder laid out like a .git for a repository. A folder that can't
# be read could hide one, so it's recorded too.
scan() {
  local found=() entry path
  find "$1" -ignore_readdir_race \
    \( -type d \( ! -readable -o ! -executable \) -printf 'U%p\0' -prune \) -o \
    \( -name .git -printf 'R%p\0' -prune \) -o \
    \( -name HEAD -printf 'H%h\0' \) >"$run/found" ||
    die "couldn't look through all of $1 for repositories"
  mapfile -d '' -t found <"$run/found"
  for entry in "${found[@]}"; do
    path="${entry:1}"
    case "$entry" in
    U*) watched+=("$path") ;;
    R*) git_entry "$path" ;;
    H*)
      if [[ -e "$path/commondir" || (-e "$path/objects" && -e "$path/refs") ]]; then
        git_folder "$path" "$path"
      fi
      ;;
    esac
  done
}

git_entry() {
  if real_folder "$1"; then
    git_folder "$1" "${1%/*}"
    if real_folder "$1/modules"; then scan "$1/modules"; fi
  else
    # A file or link that says where the repository is.
    protected+=("$1")
  fi
}

# git_folder FOLDER WORKTREE: WORKTREE is what a relative core.hooksPath starts
# from, unless the configuration names another.
git_folder() {
  local folder="$1" worktree="$2" linked linked_worktree
  git_folders+=("$folder")
  protected+=("$folder/config" "$folder/config.worktree")
  # commondir makes git read another folder's configuration, and a rebase left
  # part-way runs the commands in its list when it continues.
  watched+=("$folder" "$folder/hooks" "$folder/commondir" "$folder/rebase-merge/git-rebase-todo")
  watched_trees+=("$folder/hooks")
  read_config "$folder/config" "$worktree"
  read_config "$folder/config.worktree" "$worktree"
  for linked in "$folder"/worktrees/*; do
    real_folder "$linked" || continue
    protected+=("$linked/config.worktree")
    watched+=("$linked/commondir" "$linked/rebase-merge/git-rebase-todo")
    if [[ -f "$linked/gitdir" ]]; then
      linked_worktree="$(head -n 1 "$linked/gitdir")"
      linked_worktree="${linked_worktree%/.git}"
      read_config "$folder/config" "$linked_worktree"
      read_config "$linked/config.worktree" "$linked_worktree"
    fi
  done
}

# read_config FILE WORKTREE: record the files in the project that a git
# configuration includes, and the hooks folder it names. They're the project's
# own, so they stay writable, but a diff doesn't show the ones git ignores.
read_config() {
  local config="$1" worktree="$2" pairs=() pair value status=0
  [[ -f "$config" && -z "${configs_read["$config:$worktree"]:-}" ]] || return 0
  configs_read["$config:$worktree"]=1
  git config --file "$config" --null --get-regexp \
    '^(core\.(hookspath|worktree)|include(if\..*)?\.path)$' >"$run/config" || status=$?
  # 1 means it sets none of them.
  if ((status > 1)); then
    printf "sandbox: git can't read %q, so the hooks and files it names aren't recorded\n" "$config" >&2
    return 0
  fi
  mapfile -d '' -t pairs <"$run/config"
  for pair in "${pairs[@]}"; do
    if [[ "$pair" == core.worktree$'\n'* ]]; then
      worktree="$(absolute "${pair#*$'\n'}" "${config%/*}")"
    fi
  done
  for pair in "${pairs[@]}"; do
    [[ "$pair" == *$'\n'* ]] || continue
    value="${pair#*$'\n'}"
    case "$pair" in
    core.hookspath*)
      value="$(absolute "$value" "$worktree")"
      if [[ "$value/" == "$project"/* ]]; then
        watched+=("$value")
        watched_trees+=("$value")
      fi
      ;;
    include*)
      value="$(absolute "$value" "${config%/*}")"
      if [[ "$value" == "$project"/* ]]; then
        watched+=("$value")
        read_config "$value" "$worktree"
      fi
      ;;
    esac
  done
}

# absolute PATH BASE: PATH as git reads it, with links resolved.
absolute() {
  case "$1" in
  /*) realpath -m -- "$1" ;;
  \~/*) realpath -m -- "$home/${1:2}" ;;
  *) realpath -m -- "$2/$1" ;;
  esac
}

discover() {
  git_folders=() protected=() watched=() watched_trees=() configs_read=()
  scan "$project"
}

# find_listed LINKS LIST EXPRESSION...: run find on the paths listed in LIST,
# with LINKS as -P or -H, which says whether to follow a listed link.
find_listed() {
  # ShellCheck 0.11 asks for a starting path, but -files0-from gives them, and
  # find refuses any other beside it.
  # shellcheck disable=SC2185
  find "$1" -files0-from "$2" "${@:3}"
}

# snapshot: fill state with what each recorded path is now: its kind, mode and
# link target, and a file's contents as a hash.
declare -A state=()
snapshot() {
  local path fields=() i
  state=()
  for path in "${protected[@]}" "${watched[@]}"; do
    if [[ -e "$path" || -L "$path" ]]; then printf '%s\0' "$path"; fi
  done | sort -zu >"$run/files"
  for path in "${watched_trees[@]}"; do
    if [[ -e "$path" ]]; then printf '%s\0' "$path"; fi
  done | sort -zu >"$run/trees"
  : >"$run/hash"
  {
    if [[ -s "$run/files" ]]; then
      find_listed -P "$run/files" -maxdepth 0 -printf '%p\0%y %m %l\0'
      find_listed -P "$run/files" -maxdepth 0 -xtype f -readable -print0 >>"$run/hash"
    fi
    if [[ -s "$run/trees" ]]; then
      find_listed -H "$run/trees" -printf '%p\0%y %m %l\0'
      find_listed -H "$run/trees" -xtype f -readable -print0 >>"$run/hash"
    fi
  } >"$run/kinds"
  mapfile -d '' -t fields <"$run/kinds"
  for ((i = 0; i < ${#fields[@]}; i += 2)); do
    state["${fields[i]}"]+="${fields[i + 1]};"
  done
  if [[ -s "$run/hash" ]]; then
    sort -zu "$run/hash" | xargs -0 sha256sum --zero -- >"$run/hashes"
    mapfile -d '' -t fields <"$run/hashes"
    for path in "${fields[@]}"; do
      state["${path:66}"]+="${path:0:64}"
    done
  fi
}

# save FILE: write state, under its final name only once it's whole.
save() {
  local path
  for path in "${!state[@]}"; do
    printf '%s\0%s\0' "$path" "${state["$path"]}"
  done >"$1.part"
  mv "$1.part" "$1"
}

# compare FILE: print how state differs from the record in FILE, and count the
# differences.
differences=0
compare() {
  local fields=() paths=() path was now word covered="" i
  local -A before=()
  differences=0
  mapfile -d '' -t fields <"$1"
  for ((i = 0; i < ${#fields[@]}; i += 2)); do
    before["${fields[i]}"]="${fields[i + 1]}"
  done
  if ((${#before[@]} + ${#state[@]} == 0)); then return 0; fi
  printf '%s\0' "${!before[@]}" "${!state[@]}" | sort -zu >"$run/paths"
  mapfile -d '' -t paths <"$run/paths"
  for path in "${paths[@]}"; do
    [[ -n "$path" ]] || continue
    was="${before["$path"]:-}"
    now="${state["$path"]:-}"
    [[ "$was" != "$now" ]] || continue
    differences=$((differences + 1))
    # A new or missing folder stands for everything in it.
    if [[ -n "$covered" && "$path" == "$covered"/* ]]; then continue; fi
    word=changed
    if [[ -z "$was" ]]; then word=new; fi
    if [[ -z "$now" ]]; then word=gone; fi
    if [[ "$word" != changed ]]; then covered="$path"; fi
    printf '  %-8s %q\n           %s\n' "$word" "$path" "$(what_to_check "$path" "$word")"
  done >&2
}

what_to_check() {
  case "$2:$1" in
  gone:*) printf 'Find out why it went, and what git uses in its place.' ;;
  *:*/hooks | *:*/hooks/*) printf 'git runs the files here as hooks. Read it.' ;;
  new:*/.git) printf 'A new repository. Read its config and hooks, or where it points if it is a file.' ;;
  *:*/commondir) printf 'git reads configuration and hooks from the folder it names. Read that folder.' ;;
  *:*/git-rebase-todo) printf 'An unfinished rebase. Read its exec lines before you continue it.' ;;
  *:*/config | *:*/config.worktree) printf 'Read it for commands, such as core.fsmonitor, aliases and filters.' ;;
  *)
    if [[ -d "$1" ]]; then
      printf 'git can use this folder as a repository or for hooks, or it became unreadable. Read what it holds.'
    else
      printf "A repository's configuration uses this file. Read it."
    fi
    ;;
  esac
}

advice="Check each one before you run git there outside the sandbox; a prompt that shows git status runs git too. sandbox changed nothing back."

# A run that was killed never made its comparison, so make it now.
unfinished=0
for folder in "$records"/run.*; do
  [[ "$folder" != "$run" ]] || continue
  exec {other}>>"$folder/lock"
  if flock --nonblock "$other"; then
    if [[ -f "$folder/record" ]]; then
      if ((unfinished == 0)); then
        discover
        snapshot
      fi
      compare "$folder/record"
      unfinished=$((unfinished + differences))
    fi
    rm -r "$folder"
  fi
  exec {other}>&-
done
if ((unfinished > 0)); then
  rm -r "$run"
  printf 'sandbox: an earlier run here was killed, and these files that decide what git runs have changed since it started. %s This command was not started; run it again once you have checked.\n' "$advice" >&2
  exit 1
fi

# mount_point PATH HOW: mount PATH on itself, --bind or --ro-bind, and every
# folder between it and the project, because a folder that only contains a mount
# point could be moved aside and replaced.
declare -A mounts=()
mount_point() {
  local path="$1"
  if [[ "$path" != "$project"/* ]]; then return 0; fi
  mounts["$path"]="$2"
  path="${path%/*}"
  while [[ "$path" == "$project"/* ]]; do
    mounts["$path"]="${mounts["$path"]:---bind}"
    path="${path%/*}"
  done
}

discover
for folder in "${git_folders[@]}"; do
  mount_point "$folder" --bind
  # Only something that exists can be read-only, and git makes this folder
  # itself in most repositories.
  if [[ ! -e "$folder/hooks" && ! -L "$folder/hooks" && -w "$folder" ]]; then
    mkdir "$folder/hooks"
  fi
  if real_folder "$folder/hooks"; then mount_point "$folder/hooks" --ro-bind; fi
done
# A link can't be a mount point, so one is only recorded.
for path in "${protected[@]}"; do
  if [[ -e "$path" && ! -L "$path" ]]; then mount_point "$path" --ro-bind; fi
done
if ((${#mounts[@]} > 0)); then
  # Sorted, so a folder is mounted before what it holds.
  printf '%s\0' "${!mounts[@]}" | sort -z >"$run/mounts"
  mapfile -d '' -t paths <"$run/mounts"
  for path in "${paths[@]}"; do
    args+=("${mounts["$path"]}" "$path" "$path")
  done
fi

if ((check == 0)); then
  snapshot
  save "$run/record"
  exec {starting}>&-

  # Ctrl-C reaches the command itself; sandbox stays to compare.
  trap : INT QUIT
  status=0
  (
    exec {running}>&-
    exec bwrap --info-fd 3 "${args[@]}" -- "$@" 3>"$run/info"
  ) || status=$?

  # bwrap can end just before the last of what it started, so wait for the
  # process whose end means every other one in the sandbox is gone.
  if [[ "$(<"$run/info")" =~ \"child-pid\":\ *([0-9]+) ]]; then
    pid="${BASH_REMATCH[1]}"
    for ((tries = 0; tries < 1000; tries++)); do
      if [[ ! -e "/proc/$pid" ]] || grep -qs '^State:[[:space:]]*Z' "/proc/$pid/status"; then break; fi
      sleep 0.01
    done
    if ((tries == 1000)); then
      die "the sandbox hasn't stopped (process $pid), so nothing was compared; the next run here will"
    fi
  fi

  discover
  snapshot
  compare "$run/record"
  # Not while another run is starting: it looks through these folders.
  flock "$records/starting.lock" rm -r "$run"
  if ((differences > 0)); then
    printf 'sandbox: these files, which decide what git runs, changed during this run. %s The command itself exited %d.\n' "$advice" "$status" >&2
    exit 1
  fi
  exit "$status"
fi
rm -r "$run"

# --check: whether each exists outside, and whether it's visible inside. The
# sandbox's own home can hold a file of the same name, such as OMP's
# sign-ins for this project, so what counts is whether it's the same file.
bwrap "${args[@]}" -- true || die "the sandbox didn't start, so nothing was checked"
visible=0
for path in "${secrets[@]}"; do
  if ! outside="$(stat -Lc %d:%i "$path" 2>/dev/null)"; then
    printf "hidden   %s (doesn't exist outside, so this proves nothing)\n" "$path"
  elif [[ "$(bwrap "${args[@]}" -- stat -Lc %d:%i "$path" 2>/dev/null)" == "$outside" ]]; then
    printf 'VISIBLE  %s (exists outside)\n' "$path"
    visible=1
  else
    printf 'hidden   %s (exists outside)\n' "$path"
  fi
done
if ((visible == 1)); then
  printf 'sandbox: something it should hide is visible\n' >&2
  exit 1
fi
printf 'sandbox: everything it should hide is hidden\n'
