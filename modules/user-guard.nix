# Refuses a switch that would leave you on an account you can't log in to
# (#293). When `user` in flake.nix doesn't match your account, switching
# creates that user without a password, and NixOS removes the account it
# declared before, with its password; booting an older generation doesn't
# bring the password back.
#
# The check runs before every switch, boot and test. It refuses when the
# configured user has no password set and another account (UID 1000 to 59999)
# does. A fresh nixos-install passes, since no account has a password yet. It
# reads only each password's status, with `passwd -S`, never the password.
{
  lib,
  pkgs,
  user,
  ...
}:
let
  # glibc keeps getent in an output of its own, not in bin (#295).
  getent = lib.getExe' pkgs.glibc.getent "getent";
  # Where NixOS's own passwd wrapper points.
  passwd = lib.getExe' pkgs.shadow.out "passwd";
  awk = lib.getExe pkgs.gawk;
in
{
  system.preSwitchChecks.hallowUser = ''
    user=${lib.escapeShellArg user}

    # P when the account has a usable password; L (locked) and NP (none) don't.
    # A failure here stops the check, and with it the switch.
    password_status() {
      ${passwd} -S "$1" | ${awk} '{ print $2 }'
    }

    user_status=none
    if ${getent} passwd "$user" >/dev/null; then
      user_status=$(password_status "$user")
    fi
    if [ "$user_status" = P ]; then
      exit 0
    fi

    accounts=$(${getent} passwd)
    others=()
    while IFS=: read -r name _ uid _; do
      if [ "$uid" -lt 1000 ] || [ "$uid" -ge 60000 ] || [ "$name" = "$user" ]; then
        continue
      fi
      status=$(password_status "$name")
      if [ "$status" = P ]; then
        others+=("$name")
      fi
    done <<<"$accounts"

    # No account has a password yet, as on a fresh install: no one to lock out.
    if [ "''${#others[@]}" -eq 0 ]; then
      exit 0
    fi

    if [ "$user_status" = none ]; then
      problem="this machine has no account \"$user\""
    else
      problem="the account \"$user\" has no password"
    fi
    echo "ERROR: flake.nix sets user = \"$user\", but $problem."
    echo "  You log in as: ''${others[*]}. Switching would leave you on \"$user\", which no password opens, and may remove the account you use now."
    echo "  Set user in flake.nix to the name you log in with (whoami prints it), then switch again."
    echo "  To move to a new account on purpose, create it with a password first, then switch: sudo useradd -m $user && sudo passwd $user"
    exit 1
  '';
}
