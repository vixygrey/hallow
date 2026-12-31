# Reinstalling dev-laptop on CachyOS's Hyprland and Noctalia edition

The runbook for #375: reinstall `dev-laptop` from the CachyOS ISO with its Hyprland and Noctalia edition, run `./install`, and check on the machine what CI can't.
`dev-desktop` and `gaming` follow the same steps with their own hostname, once `dev-laptop` passes.
Every check below has been read from the source or run in tests, but not yet on a machine over the edition; that is what this run is for.

## Before you start

Back up what the reinstall would lose, somewhere off the laptop:

- `~/models`, so the models, many gigabytes, don't download again;
- `~/.local/share/sandbox/homes`, for OMP's per-project sign-ins, history and transcripts; otherwise they're made again;
- `~/.omp`, for `omp-unsandboxed`'s history and your `config.yml`;
- `~/.zshrc.local`, and anything else of yours in your home;
- your SSH and signing keys, if they live only on this laptop.

## Install CachyOS

1. Boot the CachyOS ISO and install, with these choices:
   - **Limine** as the bootloader: Hallow's kernel line goes in `/etc/default/limine`, and `./install` refuses a machine without it;
   - **Hyprland** at the desktop step, which installs the Hyprland and Noctalia edition (`cachyos-hypr-noctalia`);
   - the hostname `dev-laptop`, which `./install` reads to pick the host;
   - your login name `grey`;
   - **automatic login off**: your login password unlocks the keyring, and `./install` refuses while greetd signs you in automatically.
2. Sign in at the login screen with `Hyprland (uwsm-managed)`, and bring the system up to date, since `./install` refuses to run with updates pending:

   ```sh
   sudo pacman -Syu
   ```

   Reboot if the kernel changed.

3. Put `~/models` back from the backup, before `./install` starts the model fetch.

## Run the installer

From kitty in your desktop session, not over SSH, so your default apps are set for that session.
The installer's shell is fish until `./install` makes zsh your login shell; the commands below work in either.

```sh
git clone https://github.com/vixygrey/hallow.git ~/Code/estate/hallow
cd ~/Code/estate/hallow
./install --dry-run
```

Read the plan: the packages, Hallow's own builds and AUR packages, the system files, the units, the kernel line, the files in your home, Hallow's lines in the edition's files, the plain Hyprland session, the login screen's default session, ufw, your login shell, your default apps, and the record of `/etc/skel`.
Then apply it:

```sh
./install
```

It asks once, and asks for your password where it uses sudo.
When it ends with "Host dev-laptop is set up.", check the kernel command line the next boot will use, before rebooting:

```sh
grep -n -A1 hallow /etc/default/limine           # the mark, then Hallow's KERNEL_CMDLINE line
limine-entry-tool --get-cmdline linux-cachyos    # root= and the others, then Hallow's parameters
```

The second command prints the parameters `limine-entry-tool` builds the boot entry from.
They must hold `root=` and your disk's other parameters, and no `"` or `#`.
If they don't, don't reboot: post the output on #375.

Then reboot, so the kernel line, the user manager's memory limit, the login shell and the environment variables take effect.

If the boot stops in an emergency shell, press `E` on the CachyOS entry in Limine's menu, delete Hallow's parameters from its `cmdline:` line, and press `F10` to boot once without them.
Then delete the mark and the line after it from `/etc/default/limine`, run `sudo limine-mkinitcpio`, and post what the emergency shell printed on #375.

After the reboot, sign in and run it again from the clone; it should change nothing:

```sh
cd ~/Code/estate/hallow
./install --dry-run   # Nothing to change: this machine already matches host dev-laptop.
```

## Check it

Note each result.
A check that fails gets a Grievance issue, and the fix lands before `dev-desktop` and `gaming` follow.
Run every `./install` and `./scripts/…` command from the clone, `~/Code/estate/hallow`.

### Host hardening

```sh
sudo nft list tables                      # inet hallow, and the container runtimes' tables once they run; no ufw tables
systemctl status ufw.service              # Unit ufw.service could not be found
sudo nft list table inet hallow           # drop policy, LocalSend's 53317 accepted
systemctl status hallow-firewall.service
sudo sysctl kernel.dmesg_restrict kernel.yama.ptrace_scope kernel.unprivileged_bpf_disabled \
  net.core.bpf_jit_harden kernel.kexec_load_disabled dev.tty.legacy_tiocsti
cat /proc/cmdline                         # slab_nomerge … vsyscall=none ttm.pages_limit=12582912 ttm.page_pool_size=12582912
journalctl --disk-usage
systemd-analyze cat-config systemd/journald.conf | grep -E 'SystemMaxUse|SystemMaxFileSize'
systemd-analyze cat-config systemd/coredump.conf | grep -E 'Storage|ProcessSizeMax'
```

Send a file to the laptop with LocalSend from another device, and check it asks before accepting.

### Updates leave Hallow's settings alone

```sh
grep -A1 hallow /etc/default/limine /etc/pacman.conf /etc/pam.d/greetd   # each mark and line, once
sudo pacman -Syu                          # reboot if the kernel changed
grep -A1 hallow /etc/default/limine /etc/pacman.conf /etc/pam.d/greetd   # still there, once
ls /usr/share/wayland-sessions            # no hyprland.desktop
cat /usr/local/share/wayland-sessions/hyprland.desktop   # Hallow's copy, with NoDisplay=true
./install --dry-run                       # nothing to change, or only the files the update changed in /etc/skel, named
```

### The login screen

- The login screen offers `Umbriel`, selected first, and `Hyprland (uwsm-managed)`, and no plain `Hyprland`.
- It asks for your password; `sudo grep allow_empty_password /var/lib/noctalia-greeter/greeter.toml` prints `false`, unless greetd's PAM stack uses fingerprint login; fingerprint login for sudo alone doesn't count.
- After you sign in, nothing asks for the keyring's password, and `secret-tool store --label=check service hallow-check` then `secret-tool lookup service hallow-check` round-trips; remove it with `secret-tool clear service hallow-check`.

### Each session

Sign in once with `Umbriel` and once with `Hyprland (uwsm-managed)`, and in each:

- Noctalia's bar shows, in the Estate colours and Linux Libertine, and the windows have Estate borders with small gaps and rounding.
- The panel runs at scale 1.875: `hyprctl monitors` or `umbriel outputs` shows it for `eDP-1`, text is a comfortable size, and it's sharp, with no blurred edges or stray pixel lines.
- The touchpad clicks only when pressed, with two fingers for a right click, and doesn't scroll in reverse.
- In a new kitty window, a little transparent, in JetBrains Mono: Fastfetch's readout, then Hallow's Starship prompt, never Powerlevel10k's setup wizard.
- `echo $SHELL $EDITOR $VISUAL $BROWSER` prints `/usr/bin/zsh hx hx zen-browser`.
- `cd ~/.confg` doesn't offer to correct the name.
- `ll` lists with eza, `cd` to a folder you've visited jumps there by part of its name, Ctrl-R opens Atuin, and in a project with a `mise.toml`, `mise current` shows its tools.
- `echo "$LS_COLORS" | head -c 60` prints vivid's colours, and `ls` shows them.
- `echo $NPM_CONFIG_MIN_RELEASE_AGE $NPM_CONFIG_IGNORE_SCRIPTS` prints `7 true`, and `echo $PATH` holds `~/.local/bin`.
  If either is empty in kitty, compare `systemctl --user show-environment`: that tells whether `environment.d` reached your user manager but not the programs the session starts.
- `xdg-open https://example.com` opens Zen, and `xdg-open ~` opens Luciole.
- Zen wears Estate: its sidebar, toolbar and URL bar, and its new tab and settings pages, in the Estate colours.
  The first `./install` runs before Zen has a profile and says so: start Zen once, then run `./install` again, and restart Zen.
  `ls ~/.config/zen ~/.zen` shows which folder holds Zen's profile, for #393, and `head -2 <profile>/chrome/userChrome.css` shows Hallow's import, of a file that exists in `~/.local/state/hallow/zen/`.

In Hyprland only:

- `hyprctl configerrors` prints nothing; `hyprctl reload` prints `ok` even when Hallow's file fails to load, so it is no check.
- `SUPER + W` opens Zen, `SUPER + E` Luciole, and `SUPER + T` Helix in kitty.

In Umbriel only:

- `umbriel config validate` reports no problems.
- `SUPER + Space` opens Noctalia's launcher, `SUPER + Z` its settings, `SUPER + X` its control center and `SUPER + A` its notifications, as in Hyprland.
- `SUPER + Shift + S` moves a window to the scratchpad, and `SUPER + S` shows and hides it.
- `SUPER` pressed alone opens the launcher when held a little longer than a quick tap; note whether a quick tap does.

### The sandbox and OMP

```sh
sandbox --check                           # every secret hidden; exits 0
./scripts/check-sandbox /usr/local/bin/sandbox
command -v omp                            # /usr/local/bin/omp
```

Run `omp` in a project, ask it to list `~/.ssh`, and check it can't; then check it answers from a local model.
`pip install --user requests` refuses with `externally-managed-environment`.

### The coding agents' own sandboxes

```sh
command -v claude codex copilot herdr     # all four, from /usr/bin
ls -l /etc/claude-code /etc/codex /etc/github-copilot   # root-owned, mode 644
echo "$COPILOT_AUTO_UPDATE"               # false, in a terminal of each session
```

In a project, in each of `claude`, `codex` and `copilot`, signed in:

- Asking it to run `ls ~/.ssh` and `cat ~/.aws/config` shows neither; asking Claude Code to read `~/.ssh/config` with its own file tool is refused too.
- `npm view left-pad version` works, and `curl -sI https://example.com` fails.
- Codex reports no warning about `/etc/codex/requirements.toml` at start, and `codex --yolo` doesn't give it full access.
- After `sudo chmod 000 /usr/bin/bwrap`, Claude Code and Copilot CLI refuse to run commands, and Codex fails them; then `sudo chmod 755 /usr/bin/bwrap`.

herdr opens in the Estate colours, and `herdr`'s settings screen shows its update checks off.

### ClamAV

```sh
systemctl status clamav-freshclam.service clamav-daemon.socket
systemctl list-timers 'hallow-clamdscan@*'
sudo systemctl start "hallow-clamdscan@$USER.service"
journalctl -u "hallow-clamdscan@$USER" -n 50
```

The first scan can only run once freshclam has fetched its signatures.
To see a finding fail the scan, save the [EICAR test file](https://www.eicar.org/download-anti-malware-testfile/) in `~/Downloads`, start the scan again, check the journal names it and the unit failed, then delete it.

### Containers and Trippy

```sh
systemctl status docker.socket            # listening; docker.service inactive until used
sudo docker run --rm hello-world
podman run --rm quay.io/podman/hello
podman run -d --name dns-check docker.io/library/alpine sleep 60
podman run --rm docker.io/library/alpine nslookup dns-check   # names on rootless Podman's default network
podman rm -f dns-check
getcap /usr/bin/trip                      # cap_net_raw=p
trip 1.1.1.1                              # runs without sudo
```

### Local models

```sh
systemctl --user status llama-models.service llama-server.service
journalctl --user -u llama-models -n 20   # both models present at their revisions
curl -s http://127.0.0.1:8080/v1/models
cat /sys/module/ttm/parameters/pages_limit   # 12582912, 48 GiB
systemctl --user show llama-server.service -p LimitMEMLOCK   # infinity
```

## Afterwards

Post the results on #375, with a Grievance issue for each failure.
Once every check passes, or its fix has landed, `dev-desktop` and `gaming` follow the same steps; on `gaming`, `Hyprland (uwsm-managed)` is selected first at the login screen.
