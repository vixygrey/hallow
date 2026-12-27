# Reinstalling dev-laptop on CachyOS

The runbook for step 7 of #347: reinstall `dev-laptop` from Ryoku's CachyOS ISO, run `./install`, and check on the machine what CI can't.
Until #375 rewrites it for CachyOS's Hyprland and Noctalia edition, this is the only place that says how to run the installer.
Every check below has been read from the source or run in tests, but not yet on this machine; that is what this run is for.

## Before you start

Back up what the reinstall would lose, somewhere off the laptop:

- `~/models`, so the models, many gigabytes, don't download again;
- `~/.local/share/sandbox/homes`, for OMP's per-project sign-ins, history and transcripts; otherwise they're made again;
- `~/.omp`, for `omp-unsandboxed`'s history and your `config.yml`;
- `~/.zshrc.local`, and anything else of yours in your home;
- your SSH and signing keys, if they live only on this laptop.

## Install CachyOS with Ryoku

1. Boot Ryoku's CachyOS ISO and install, with these choices:
   - the hostname `dev-laptop`, which `./install` reads to pick the host;
   - your login name `grey`;
   - **automatic login off**: `./install` sets the keyring to unlock with your login password, and refuses while SDDM signs you in automatically;
   - **Ryoku's optional downloads off**, OMP above all: Hallow installs OMP behind the sandbox, and Ryoku's copy would land in `~/.local/bin`, ahead of it.
2. Sign in to the Ryoku desktop, and bring the system up to date, since `./install` refuses to run with updates pending:

   ```sh
   sudo pacman -Syu
   ryoku update
   ```

   Reboot if the kernel changed.

3. Put `~/models` back from the backup, before `./install` starts the model fetch.

## Run the installer

From a terminal on the Ryoku desktop, not over SSH: the keyring and the Estate look need your Ryoku session.

```sh
git clone https://github.com/vixygrey/hallow.git ~/Code/estate/hallow
cd ~/Code/estate/hallow
./install --dry-run
```

Read the plan: the packages, Hallow's own builds and AUR packages, the system files, the units, the kernel line, the files in your home, the vault, the keyring and the look.
Then apply it:

```sh
./install
```

It asks once, and asks for your password where it uses sudo or Ryoku asks for an administrator.
When it ends with "Host dev-laptop is set up.", check the kernel command line the next boot will use, before rebooting:

```sh
grep -n -A1 hallow /etc/default/limine           # the mark, then Hallow's KERNEL_CMDLINE line
limine-entry-tool --get-cmdline linux-cachyos    # root= and the others, then quiet splash, Hallow's parameters
```

The second command prints the parameters `limine-entry-tool` builds the boot entry from.
They must hold `root=` and your disk's other parameters, and no `"` or `#`.
If they don't, don't reboot: post the output on #347.

Then reboot, so the kernel line, the user manager's memory limit and the environment variables take effect.

If the boot stops in an emergency shell, press `E` on the CachyOS entry in Limine's menu, delete Hallow's parameters from its `cmdline:` line, and press `F10` to boot once without them.
Then delete the mark and the line after it from `/etc/default/limine`, run `sudo limine-mkinitcpio`, and post what the emergency shell printed on #347.

After the reboot, sign in and run it again; it should change nothing:

```sh
./install --dry-run   # Nothing to change: this machine already matches host dev-laptop.
```

## Check it

Note each result.
A check that fails gets a Grievance issue, and the fix lands before the cut-over.

### Host hardening

```sh
sudo nft list tables                      # inet hallow beside Ryoku's ryoku_kill_switch
sudo nft list table inet hallow           # drop policy, LocalSend's 53317 accepted
systemctl status hallow-firewall.service
sysctl kernel.dmesg_restrict kernel.yama.ptrace_scope kernel.unprivileged_bpf_disabled \
  net.core.bpf_jit_harden kernel.kexec_load_disabled dev.tty.legacy_tiocsti
cat /proc/cmdline                         # slab_nomerge … vsyscall=none ttm.pages_limit=12582912 ttm.page_pool_size=12582912
journalctl --disk-usage
systemd-analyze cat-config systemd/journald.conf | grep -E 'SystemMaxUse|SystemMaxFileSize'
systemd-analyze cat-config systemd/coredump.conf | grep -E 'Storage|ProcessSizeMax'
```

Send a file to the laptop with LocalSend from another device, and check it asks before accepting.

### Ryoku leaves Hallow's settings alone

```sh
grep -A1 hallow /etc/default/limine      # Hallow's mark and line, once
ryoku doctor
ryoku update
grep -A1 hallow /etc/default/limine      # still there, once
./install --dry-run                       # still nothing to change
```

### The desktop

- The Estate colours, fonts and window look are on, and Fastfetch shows the CachyOS logo in Estate colours.
- In a new kitty window: `echo $EDITOR $VISUAL` prints `hx hx`, and Starship shows Hallow's prompt.
- Ryoku's launcher opens Helix as the editor.
- The Hub's Environment page still holds anything you added there before, beside `EDITOR` and `VISUAL`.
- `ryoku keyring status` reports unlock-on-login, and nothing asks for the keyring's password after you sign in.
- `ryoku vault status` reports the wiring opted out, and `~/.omp/agent/AGENTS.md` has no `ryoku-vault` block.
- `pip install --user requests` refuses with `externally-managed-environment`.
- `echo "$LS_COLORS" | head -c 60` prints vivid's colours, and `ls` shows them.
- `echo $NPM_CONFIG_MIN_RELEASE_AGE $NPM_CONFIG_IGNORE_SCRIPTS` prints `7 true`.
  If either is empty in kitty, compare `systemctl --user show-environment`: that tells whether `environment.d` reached your user manager but not the programs Hyprland starts.

### The sandbox and OMP

```sh
cd ~/Code/estate/hallow
sandbox --check                           # every secret hidden; exits 0
./scripts/check-sandbox /usr/local/bin/sandbox
command -v omp                            # /usr/local/bin/omp
```

Run `omp` in a project, ask it to list `~/.ssh`, and check it can't; then check it answers from a local model.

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

Post the results on #347, with a Grievance issue for each failure.
Once every check passes, or its fix has landed, `dev-desktop` and `gaming` follow the same steps, and the cut-over (step 8) can start.
