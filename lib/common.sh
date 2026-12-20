# Helpers every part of ./install uses. Sourced by ./install, never run.

# die MESSAGE [LINE...]: print an ERROR: line, then any further lines, and exit 1.
die() {
  printf 'ERROR: %s\n' "$1" >&2
  shift
  if (($#)); then
    printf '%s\n' "$@" >&2
  fi
  exit 1
}

say() {
  printf '%s\n' "$@"
}

# need COMMAND HINT: stop unless COMMAND is on PATH, saying how to get it.
need() {
  command -v "$1" >/dev/null 2>&1 || die "$1 is not installed." "$2"
}

# confirm QUESTION: ask on the terminal; true only for an explicit yes.
confirm() {
  local answer
  [[ -t 0 ]] || die "cannot ask whether to apply the plan: standard input is not a terminal." \
    "Run ./install in a terminal, or pass --yes to apply without asking."
  read -r -p "$1 [y/N] " answer
  [[ "$answer" == [yY] || "$answer" == [yY][eE][sS] ]]
}

# read_list FILE: set LIST to the package names in FILE. A # starts a comment,
# blank lines are skipped, and anything that isn't a package name stops the
# install with the file and line. It sets a variable rather than printing, so
# that it runs in the installer's own shell and die stops the install.
read_list() {
  local file="$1" line number=0
  LIST=()
  [[ -r "$file" ]] || die "cannot read $file"
  while IFS= read -r line || [[ -n "$line" ]]; do
    number=$((number + 1))
    line="${line%%#*}"
    line="${line#"${line%%[![:space:]]*}"}"
    line="${line%"${line##*[![:space:]]}"}"
    [[ -n "$line" ]] || continue
    [[ "$line" =~ ^[a-z0-9@_+][a-z0-9@._+-]*$ ]] ||
      die "$file:$number: '$line' is not a package name."
    LIST+=("$line")
  done <"$file"
}
