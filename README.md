<img src=".assets/hallow-masthead.jpeg" alt="hallow, consecrated ground: a Ryoku on NixOS machine, consecrated in one flake. Five candles burn on a Gothic stone altar marked with a crimson pentagram, under a crescent moon and falling petals." width="100%">

# 🕯️ Hallow

Hallow consecrates a **Ryoku on NixOS** machine.
It is a Nix flake: the Ryoku desktop, dressed in Estate, with your shell, your sigils (configuration files) and the applications you choose.
Nothing changes until you build it, and `nh os switch` shows you what will change first.

One flake, three hosts, shared modules:

| Host          | What it gets                                                                                                                                                                                           |
| :------------ | :----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `gaming`      | Ryoku (Hyprland), Estate, Steam (with a gamescope session at login), gamemode, MangoHud, Heroic, Proton-GE, and the CachyOS kernel with the LAVD scheduler                                             |
| `dev-desktop` | The Framework Desktop (Ryzen AI Max 300): Ryoku (Hyprland), Estate, every circle, direnv with nix-direnv, Framework firmware updates, and up to 48 GiB of RAM for the GPU (`hallow.circles.ai.gttGiB`) |
| `dev-laptop`  | The Framework Laptop 13 (Ryzen AI 300): the same as `dev-desktop`, plus Framework's laptop fixes (suspend, fingerprint reader, brightness sensor, power profiles)                                      |

nixpkgs and Home Manager follow NixOS 26.11.
Ryoku is pinned to a commit from its own stable lane, with its own pinned package set.

## The circles

The applications come in circles, one toggle each (`hallow.circles.<name>.enable`), set per host in `hosts/<host>/default.nix`.
`terminal` and `desktop` are on every host; the rest are on the two dev machines.

| Circle      | What it summons                                                                                                                                                                                                                                                                      |
| ----------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| `terminal`  | Helix (your editor), vivid, ouch, Atuin, glow, eilmeldung, Zellij, aria2, duf, Harlequin, aerc, calcurse, ncdu, lnav, Nerdlog, jless, bandwhich                                                                                                                                      |
| `desktop`   | LibreOffice, calibre, Bitwarden, Obsidian                                                                                                                                                                                                                                            |
| `developer` | uv, xh, mkcert, pnpm, Prettier, ESLint, stylelint, Ruff, ShellCheck, shfmt, pre-commit, gitleaks, ast-grep, delta, Posting, d2, mermaid-cli, gitlogue, yq, lazygit, TypeScript, rustup, Croft, ungoogled-chromium, `sandbox` (runs untrusted builds where they see only the project) |
| `cloud`     | AWS CLI v2, Granted, AWS CDK CLI, Session Manager plugin                                                                                                                                                                                                                             |
| `security`  | Trivy, Gitleaks, iamlive, ssh-audit, age, libfido2 (`fido2-token`), libsecret (`secret-tool`)                                                                                                                                                                                        |
| `ai`        | llama.cpp with Vulkan, serving Mistral Small 3.2 and Inkling 2 Mini on `127.0.0.1:8080`; the Hugging Face CLI (`hf`)                                                                                                                                                                 |
| `other`     | rootless Podman and podman-compose, OMP (sandboxed; `omp-unsandboxed` outside), rsync, rclone, watchexec, Trippy, doggo, nmap, Lazydocker, dive, hadolint, actionlint, typos, oxipng, jpegoptim, caligula                                                                            |

Ryoku already brings Starship, Fastfetch, yazi, bat, eza, fzf, zoxide and mise, so the circles leave those to Ryoku.
Everything comes from nixpkgs except iamlive and Croft, which nixpkgs lacks: `pkgs/` pins each to its upstream release by sha256.
Only Obsidian, Steam, and Ryoku's Apple cursor theme are unfree, and each is allowed by name through `hallow.unfree`.

Accounts, vaults, cloud credentials and keys stay your own work: Hallow installs the tools and draws their sigils, nothing more.

## Who owns what

- **Ryoku** owns the desktop: compositors, shell, bars, launcher, Hub, lock screen, SDDM theme, and app theming through matugen. It also owns `~/.config/ryoku`; its module refuses Home Manager files there, except under `~/.config/ryoku/user_edits/`.
- **Ryoku materializes its own configs** into `~/.config` at every login. Where it ships a file Hallow also wants, Hallow uses the way in Ryoku provides for that kind of file, and never writes the file itself ([ADR-0006](docs/decisions/0006-ryoku-files-by-ryokus-own-mechanisms.md)):
  - **yazi and btop**, which Ryoku lays from its own copy every time: Hallow's versions are copied into `~/.config/ryoku/user_edits/` as regular files on each switch, and Ryoku lays them on top. A change reaches `~/.config` at the next login, or right away with `systemctl --user restart ryoku-materialize`.
  - **Yazi's theme**, which matugen would otherwise rewrite from the palette: Hallow's theme goes into `user_edits` the same way, and `estate-look` turns Yazi off in the Hub's list of apps matugen themes. The other apps on that list keep your choices.
  - **Fastfetch and Starship**, which Ryoku writes once and then leaves to you and the Hub: Hallow's Fastfetch config travels in the Estate rice, and its prompt is a Starship layout named `estate`. `estate-look` applies both, with their palettes fixed so they keep Estate's colours. Changes you make in the Hub stay until Hallow's versions change, when the next login reapplies Estate.
- **This flake** adds Estate on top, without touching Ryoku's files:
  - the Estate colour theme, as a Ryoku user theme (`~/.local/share/ryoku/themes/estate/`);
  - the Estate rice: fonts, Hyprland window look, the lock screen choice, and Hallow's Fastfetch readout;
  - Hallow's prompt, as a Starship layout named `estate` (`~/.config/starship/layouts/estate.toml`);
  - a login service, `estate-look`, that installs and applies the rice, selects the prompt, then selects the theme, whenever any of them changes. Hub tweaks between rebuilds are left alone;
  - Hallow's hand-drawn Estate sigils for Kitty, Fastfetch, btop, yazi, bat, Helix, Zellij, vivid (`LS_COLORS`), lazygit, Lazydocker, Trippy, Croft and OMP. Fastfetch uses a compact NixOS logo in Estate colours, icon-and-label system, desktop and hardware rows, and GPU memory usage when reported. Where matugen also themes an app, Hallow's sigil wins.
- **Network and system hardening** is in `modules/common.nix`, so every host gets it: a default-deny inbound firewall on nftables with the container bridges trusted, the kernel and sysctl hardening set, and journald and coredump caps ([ADR-0008](docs/decisions/0008-host-hardening.md)).
- **Your own settings** go in `~/.zshrc.local`, which Home Manager never touches.

## Layout

```
flake.nix                 hosts and inputs; set your login name here (`user`)
theme/palette.json        Estate's colours, generated from Gildframe's estate.kdl
estate/palette.nix        the palette, read into Nix
estate/lockscreen/estate/ optional: an Estate lock screen skin (see docs)
modules/common.nix        nix, boot, locale, audio, your user, Home Manager wiring, `nh`
modules/ryoku.nix         the Ryoku desktop and its options
modules/estate.nix        the console colours, and the Ryoku Estate home module
modules/gaming.nix        CachyOS kernel and cache, scx_lavd, AMD graphics, Steam and friends
modules/dev.nix           what both dev machines get: circles, Docker, VM tools, fwupd
modules/circles/          one module per circle, each with its own toggle
pkgs/                     the apps nixpkgs lacks, pinned by sha256
home/common.nix           zsh, Kitty, Starship, yazi, btop and bat
home/zen.nix              Zen, as the default browser, with Ryoku's palette extension
home/estate-ryoku.nix     the Estate theme, rice, lock skin install and estate-look service
dotfiles/                 the sigils, as the files each tool reads
docs/ryoku-authoring.md   fonts, and authoring lock screens, bar styles, panels and widgets
docs/helix-guide.md       a Helix reference, also placed on your Desktop
hosts/<host>/             each host's imports and hardware
scripts/                  ./scripts/verify and the checks it runs
```

## Installing on a new machine

Run these on the machine you are installing, in order.
Where a command differs by host, each host has its own.

1. Install NixOS 26.11 from the ISO, as usual, and log in as the user you created.
   Note the `system.stateVersion` the installer wrote, which step 5 needs:

   ```sh
   grep -n stateVersion /etc/nixos/configuration.nix
   ```

2. Open a shell with git in it, and run steps 3 to 6 inside it.
   A fresh NixOS has no git, and the clone and the first build both need it.
   Hallow installs git itself, so you need this shell only this once.

   ```sh
   nix-shell -p git
   ```

3. Clone Hallow to `~/nixos-config`, the path Hallow's configuration expects:

   ```sh
   git clone https://github.com/vixygrey/hallow ~/nixos-config
   cd ~/nixos-config
   ```

4. Replace the placeholder hardware file with the one the installer wrote, for the host you are installing.
   `gaming`:

   ```sh
   cp /etc/nixos/hardware-configuration.nix hosts/gaming/hardware-configuration.nix
   ```

   `dev-desktop`:

   ```sh
   cp /etc/nixos/hardware-configuration.nix hosts/dev-desktop/hardware-configuration.nix
   ```

   `dev-laptop`:

   ```sh
   cp /etc/nixos/hardware-configuration.nix hosts/dev-laptop/hardware-configuration.nix
   ```

5. Set your login name, and check the state version.
   `user` in `flake.nix` is the account Hallow sets up: your desktop, shell and sigils go to it.
   It ships as the maintainer's, `grey`, so set it to yours:

   ```sh
   sed -i "s/user = \"grey\";/user = \"$(whoami)\";/" flake.nix
   grep -n 'user = ' flake.nix
   ```

   The `grep` should print your login name.
   Then compare each host's `system.stateVersion` with the installer's:

   ```sh
   grep -n stateVersion hosts/*/default.nix /etc/nixos/configuration.nix
   ```

   Your host's value must match the installer's.
   It is not the NixOS version you run, and it never changes.
   If it differs, set your host's to the installer's in `hosts/<host>/default.nix`.

6. Build and switch.
   The clone brings `flake.lock`, which pins every input to the versions CI checked ([ADR-0012](docs/decisions/0012-committed-flake-lock.md)), so the build has nothing to lock.
   `gaming` (the extra flags let this first build download the CachyOS kernel instead of compiling it; later builds read the cache from the config):

   ```sh
   sudo nixos-rebuild switch --flake .#gaming \
     --option extra-substituters https://cache.lantian.pub/lantian \
     --option extra-trusted-public-keys lantian:WVGO7vsRMSEN+h7Lp7kv6SAmrkEXgUGbbXm7jMDjBuQ=
   ```

   `dev-desktop`:

   ```sh
   sudo nixos-rebuild switch --flake .#dev-desktop
   ```

   `dev-laptop`:

   ```sh
   sudo nixos-rebuild switch --flake .#dev-laptop
   ```

   `warning: Git tree '…' is dirty` is expected: it is your hardware file and login name, which you commit after the first boot.
   If the build stops with `executing "git": No such file or directory`, it ran outside the step 2 shell: run `nix-shell -p git` again, then `cd ~/nixos-config`, and repeat this step.

7. Leave the git shell and reboot.
   The first switch changes the hostname, kernel options and hardware support, and some of that takes effect only at boot.

   ```sh
   exit
   sudo reboot
   ```

If Home Manager finds a file of yours where it wants to place a sigil, it moves yours aside with a `.pre-hm` suffix rather than overwriting it.

## After the first boot

1. At the login screen, pick **Ryoku (Hyprland)** for the desktop, or **Steam** for a SteamOS-like session on the gaming rig.

2. Check that Home Manager finished setting up your account:

   ```sh
   systemctl status home-manager-$USER.service
   ```

   It should say `active (exited)`.
   If it says `failed`, read why with `journalctl -b -u home-manager-$USER.service`.

3. Check that Estate applied on this first login:

   ```sh
   systemctl --user status estate-look
   ```

   It runs once at login and exits, so it should say `inactive (dead)`, with `status=0/SUCCESS` on its `Main PID` line.
   If it says `failed`, or has no `Main PID` line because it never ran, run it by hand and read its log:

   ```sh
   systemctl --user start estate-look
   journalctl --user -u estate-look
   ```

4. On the dev machines, check that the GPU memory limit took effect.
   This should print two lines, `ttm.pages_limit=…` and `ttm.page_pool_size=…`:

   ```sh
   tr ' ' '\n' < /proc/cmdline | grep ttm
   ```

   The local models download in the background after the first switch, about 34 GB.
   Follow it with the command below (Ctrl+C stops following, not the download).
   `systemctl --user status llama-models` says `active (running)` while it downloads and `active (exited)` once every model is present; until then, a request for a model still downloading fails.

   ```sh
   journalctl --user -fu llama-models
   ```

5. Run Ryoku's health check:

   ```sh
   ryoku doctor
   ```

   The lines that concern Hallow are `failed services` naming `home-manager-<you>.service` (step 2) or `estate-look.service` (step 3).
   On Ryoku-on-NixOS as Hallow pins it (`aef63d7`, December 2026), a healthy Hallow machine still shows the lines below.
   Each comes from a doctor check written for Arch that Ryoku's NixOS port doesn't adapt, traced in [#268](https://github.com/vixygrey/hallow/issues/268):

   - `ryoku-host: no supported package manager found`, printed about ten times before the report: three checks ask Arch's package manager about packages. The checks still pass.
   - `user service activation`: the check reads a service list that the NixOS port doesn't install. Don't run its suggested `sudo ryoku-host svc reconcile`; on NixOS it fails the same way, and NixOS declares those services itself.
   - `cursor theme "Bibata-Modern-Ice" is missing on disk`: the check looks only in Arch's icon folders. The theme is installed, under `/run/current-system/sw/share/icons`.
   - `memory pressure`, naming `.quickshell-wra`, a `/nix/store` name and `sleep`: these are Ryoku's own shell and its launcher under NixOS's process names, not apps of yours.
   - `✗ Prowl gateway for rashin`, which makes `ryoku doctor` end with `1 check(s) failed`: this one is a real gap. The NixOS port doesn't install the service that runs Prowl, the model gateway and code intelligence for Rashin, Ryoku's local agent daemon and dashboard, so those parts of Rashin don't work.

   Anything else it reports is worth reading.

6. Commit this machine's files: its hardware file, and your login name if you changed it.
   If git asks who you are, set `git config --global user.name` and `git config --global user.email` first.

   ```sh
   cd ~/nixos-config
   git add hosts/$(hostname)/hardware-configuration.nix flake.nix
   git commit -m "chore($(hostname)): add this machine's hardware and user"
   ```

   The commit stays on this machine; push it to a fork of your own if you want it kept elsewhere.

7. From now on, use `nh os switch`, never `nixos-rebuild`.
   It picks the host by its hostname, shows what will change, and asks before switching:

   ```sh
   nh os switch        # scry first: shows what changes, then asks before switching
   ```

   Newer packages, Ryoku and every other input arrive through Hallow's `flake.nix` and `flake.lock`, updated by a reviewed pull request and taken with `git pull --rebase` below ([ADR-0012](docs/decisions/0012-committed-flake-lock.md)).
   Don't run `nix flake update` on a machine: it rewrites the lock, and the next pull would conflict.
   Don't use `ryoku update` either, or **Update** in Ryoku's Hub, which runs it.
   `flake.nix` pins Ryoku to a commit, so it finds no newer Ryoku to lock, but it still rebuilds as root and switches to whatever your clone holds, without a preview (#312, [ADR-0016](docs/decisions/0016-pin-ryoku-to-a-commit.md)).
   Don't run `ryoku track` either: it rewrites `flake.nix` and removes the pin.
   Ryoku's update glyph in the bar and its Hub Updates page only mean a newer Ryoku exists; it arrives when a pull request moves the pin (#311).
   Ryoku has no setting yet to turn the button off.
   If it was clicked, put the clone back and switch to `main`'s inputs:

   ```sh
   cd ~/nixos-config
   sudo chown -R "$(id -un):$(id -gn)" .   # the update ran as root
   git restore flake.lock flake.nix
   nh os switch --ask
   ```

   If an update breaks something, pick the previous generation from the boot menu.

   To take Hallow's own changes, rebase your machine's commit from step 6 onto them, so your `user` line comes along:

   ```sh
   git status          # commit or put away anything else first
   git pull --rebase
   grep -n 'user = ' flake.nix   # still your login name
   ```

   If the rebase stops on a conflict in `flake.nix`, keep your `user` line and Hallow's other changes, then `git add flake.nix && git rebase --continue`.
   Never discard your `flake.nix` to get a pull through: a `user` that isn't your account would make the switch create that account without a password, and NixOS would remove yours, with its password, in every generation.
   Hallow checks for this before each switch (#293): if `user` has no password and another account does, the switch stops with `ERROR: flake.nix sets user = ...` and changes nothing.
   The check sees only whether a password is set, not whether you know it.
   A second check stops a switch whose disks this machine doesn't have, such as one built with the placeholder `hardware-configuration.nix` (#301).
   If `nh os switch` stops with `insufficient permission for adding an object to repository database .git/objects`, an earlier build ran Nix as root in the clone and wrote `flake.lock`, as installs from before the lock was committed could.
   Give the clone's files back to yourself, then run it again:

   ```sh
   sudo chown -R "$(id -un):$(id -gn)" ~/nixos-config
   ```

8. Optional: the sign-ins and choices in [Things to decide](#things-to-decide) below, such as Zen's palette bridge, OMP's cloud fallbacks, and the `docker` group.

## Keeping secrets

Code that runs as you, such as a poisoned package or a tricked coding agent, can read every file you can, and send it anywhere.
Hallow never creates, reads or writes your keys and tokens, but it sets each machine up so they needn't sit in plain files (#286).
Every host runs Ryoku's GNOME Keyring, which encrypts what it holds at rest and, on NixOS 26.11, includes an SSH agent; the first time in a session, it may ask for its password.

**SSH keys.** Best is a key that lives on a hardware security key (FIDO2), so a copied key file is useless without the device, your PIN and a touch:

```sh
fido2-token -L                                   # find the security key
fido2-token -S /dev/hidraw0                      # set its PIN once, if it has none (use the path -L printed)
ssh-keygen -t ed25519-sk -O resident -O verify-required -C "$(id -un)@$(hostname)"
```

Without one, use an ed25519 key with a passphrase, and add it to the keyring's agent once a session with `ssh-add`, so you type the passphrase once.
`echo "$SSH_AUTH_SOCK"` should print a path ending in `gcr/ssh`: Hallow points every login shell at the agent (#297).
Either kind of key can also sign your commits, as AGENTS.md describes; a security key asks for a touch each time it signs.

**AWS.** Sign in through IAM Identity Center (SSO), so sessions expire on their own, and keep no long-lived access keys in `~/.aws/credentials`:

```sh
aws configure sso          # once per profile: the start URL, region and role
assume my-profile          # Granted: signs in when needed, then sets the session in this shell
```

`aws configure list` shows where the current credentials come from; it shouldn't name a `shared-credentials-file`.

**Tokens and API keys.**

- `gh auth login` keeps GitHub's token in the keyring. For scripts, use a fine-grained token, limited to the repositories it needs, with an expiry.
- On registries such as npm, use granular tokens, read-only unless the token publishes, with an expiry.
- For API keys a tool reads from the environment, such as OMP's, store each once in the keyring, and read it in `~/.zshrc.local` instead of writing it there:

  ```sh
  secret-tool store --label="Anthropic API key" service anthropic       # paste the key at the prompt
  echo 'export ANTHROPIC_API_KEY="$(secret-tool lookup service anthropic)"' >> ~/.zshrc.local
  ```

  The file then holds no secret, and the key stays encrypted at rest. Code running as you while the keyring is unlocked can still ask for it, so this narrows the risk rather than ending it.

## Things to decide

- **Ryoku's optional apps** are set per host: the gaming rig drops Docker, VM tools, openrgb, songrec and upscale; the dev machines keep Docker and VM tools and drops the gaming tools. Docker needs `sudo` unless you join the `docker` group (see the comment in `modules/dev.nix` for why that's off by default).
- **ungoogled-chromium** is on the dev machines for testing what Chrome users see, without Google's background calls. Zen stays the default browser, and a policy stops Chromium asking to replace it. It has no Web Store, so extensions install by hand (see ungoogled-chromium's FAQ).
- **Zen follows Estate** through Ryoku's palette bridge extension, which `home/zen.nix` force-installs. The bridge's service is off until you enable it once in Ryogami, Settings, Integrations.
- **UI font.** The rice sets JetBrainsMono for both the UI and the terminal. Ryoku's own UI default is Space Grotesk. See `docs/ryoku-authoring.md`.
- **Fastfetch and Starship** show Hallow's readout and prompt, with Ryoku's palette for each pinned to `fixed`. You can still change either in the Hub; the change stays until Hallow's version changes and the next login reapplies Estate.
- **GPU memory on the dev machines.** Each sets `hallow.circles.ai.gttGiB = 48`, so the GPU may map up to 48 GiB of the 64 GB for local models. That's a ceiling, not a reservation. Memory the firmware sets aside as dedicated VRAM (the UMA frame buffer, set in the BIOS) comes out of the RAM Linux sees, before any of this applies. Keep it small and let the GTT limit do the work. Check after boot with `cat /proc/cmdline`.
- **Local models** live in `~/models`, not the Nix store. At login the `llama-models` service fetches any that are missing (about 34 GB the first time; follow it with `journalctl --user -fu llama-models`). `llama-server` starts without waiting for that, and serves them on `127.0.0.1:8080` as they arrive, loading one at a time as requests name them. The models and their pinned revisions are in `modules/circles/ai.nix`, the presets in `dotfiles/.config/llama.cpp/models.ini`. llama.cpp comes from nixos-unstable, because 26.11's is too old for Inkling 2.
- **Docker and Podman** both run on the dev machines. Podman is rootless, with Docker compatibility off, so `docker` always means Docker and `podman` always means Podman.
- **gh** isn't in any circle, but Ryoku's base set still installs it.
- **Package installs wait a week** on the dev machines (#286). pnpm, npm and uv refuse package versions published less than 7 days ago, so a poisoned release is usually caught and pulled before it reaches you, and none of them runs a package's own code while installing: pnpm blocks dependencies' build scripts (allow one by name with `allowBuilds` in a project's `pnpm-workspace.yaml`), npm runs no install scripts, and uv installs only prebuilt wheels. The cost is that an urgent fix needs a deliberate exception: for pnpm, the package under `minimumReleaseAgeExclude` in the project's `pnpm-workspace.yaml`; for npm, `--min-release-age=0` or `--ignore-scripts=false` on that one command; for uv, `--exclude-newer` on that command, or a project's own `no-build = false`. A project whose `mise.toml` pins an older pnpm or npm without these settings doesn't get them. pnpm always runs the version Hallow installs, never a downloaded one, which NixOS couldn't start: when a project pins another (as `pnpm init` does, with the newest release), pnpm prints a warning and carries on (#299). It doesn't offer `pnpm self-update` either: new versions arrive with Hallow's lock updates, like every other package (#305). pnpm's and uv's settings are Home Manager's files (`~/.config/pnpm/config.yaml` and `~/.config/uv/uv.toml`), so change them in `dotfiles/.config/`; npm's are environment variables, so `~/.npmrc` stays yours, for `npm login`.
- **OMP runs in a sandbox** on the dev machines ([ADR-0010](docs/decisions/0010-sandbox.md), [ADR-0013](docs/decisions/0013-sandbox-metadata-homes-sockets.md)). It sees the project it's started in, read-write, and, read-only, your global OMP settings and instructions (`config.yml`, `models.yml`, `APPEND_SYSTEM.md`, `AGENTS.md`, `themes`, `skills` and `extensions` in `~/.omp/agent`), and nothing else of yours: no `~/.ssh`, `~/.aws`, browser profiles, tokens, keyring or SSH agent, so a tricked agent has none of them to read or send. `sandbox COMMAND` does the same for anything else you don't trust, such as `sandbox pnpm install` in a new project. `sandbox --socket PATH COMMAND` also shows that one command one Unix socket of yours, and with it everything the socket's server offers; it refuses the sockets the sandbox always hides, such as the SSH agent's, the keyring's and Briarcrypt's. Each project gets a sandbox home of its own, in `~/.local/share/sandbox/homes`, so one project's caches never reach another's; a folder of repositories, such as `~/Projects`, counts as one project when you start there. Each home downloads its own caches, and nothing removes old ones: delete a project's folder there when you're done with it. The single home from before, `~/.local/share/sandbox/home`, is no longer used or scanned, so delete it too. Run `sandbox --check` once on each machine: it lists what the sandbox hides, and fails if any of it is visible. The cost: commits made inside aren't signed and can't be pushed. For those, and for cloud commands, run `omp-unsandboxed`, deliberately. git's own files are guarded, because a diff doesn't show them and git runs commands they name: inside, `.git/config` and `.git/hooks` are read-only, so adding a remote, setting an upstream or renaming a branch fails there (`git switch -c NAME --no-track origin/main` works). What can't be made read-only, such as a new repository in a subfolder, is compared when the command ends: `sandbox` names each change and exits 1, and changes nothing back. A tool that creates a repository on purpose is named too, and so is a change you make outside meanwhile. The report comes at the end, so until then don't run git in that project outside the sandbox; a prompt that shows git status runs git too. Any other agent CLI you install runs as you, with everything you can read, unless you start it with `sandbox`.
- **Outbound traffic is open.** The firewall denies what comes in, not what goes out, and Hallow doesn't run OpenSnitch, a firewall that asks about each program's outbound connections: on NixOS its rules stop matching after most updates ([ADR-0011](docs/decisions/0011-no-opensnitch.md)). Code you run outside the sandbox can send anything you can read.
- **ClamAV scans where malware usually lands, weekly, on the dev machines** (`hallow.clamav.enable`, #286), at noon on Sundays, or at the next start if the machine was off; `gaming` leaves it off. It covers `~/Downloads`; `~/.local/bin`, which is on PATH; what runs at login (`~/.config/autostart`, `~/.config/systemd/user`); launcher entries (`~/.local/share/applications`); the sandbox's homes, where untrusted builds write; and `/tmp`, `/var/tmp` and `/dev/shm`, which anyone can write to. `/tmp` and `/dev/shm` empty at each restart, so it only sees what's there at the time. It doesn't scan the rest of your home, such as a project's `node_modules`. The list is in `modules/clamav.nix`. It scans regular files only, so the sockets programs keep in `/tmp` aren't reported as errors (#298). It finds known malware by signature, updated hourly, and nothing it hasn't seen before. It reports to the journal and doesn't delete or move anything: read the last scan with `journalctl -u clamdscan -n 50`. A finding marks the scan failed, and so does a real error; the journal says which. The cost is memory: the daemon keeps every signature loaded, about 980 MB measured on `dev-laptop`, and briefly holds two copies while new ones load; `systemctl status clamav-daemon` shows it on your machine. Set `hallow.clamav.enable = false;` in a host's `default.nix` to turn it off.
- **Croft wears Estate** through a theme-only extension in `~/.config/croft/extensions/theme-estate/`. The first switch selects it by writing `~/.config/croft/config.json`, only if that file doesn't exist yet. After that the file is Croft's, and its theme picker is yours. On a machine where Croft already has a config, pick **Estate** once in Croft's theme picker. Disable the extension in Croft's Extensions view rather than uninstalling it: Home Manager owns its file.
- **Croft releases often.** To update it, change `version` and `hash` in `pkgs/croft.nix` together, from the release's `SHA256SUMS`.
- **OMP runs on the local models**, falling back to GPT, then Claude, then Gemini, when llama-server can't answer. `~/.omp/agent/models.yml` and `APPEND_SYSTEM.md` are Home Manager's. `APPEND_SYSTEM.md` makes Mermaid OMP's diagram tool, rendered with `mmdc`. `config.yml` is written once, only if it doesn't exist yet, with the model roles, the fallbacks and the Estate theme. It also turns off OMP's first-run setup wizard, whose theme page would replace Estate (#322); `omp-unsandboxed setup` still opens it. After that it's OMP's, so later changes to `dotfiles/.omp/agent/config.yml` won't reach a machine that already has one. Sandboxed OMP can read it but not change it, so saving a choice in `/settings` or `/model` fails there: save it in `omp-unsandboxed`, and every project gets it. Sign-ins, prompt history and transcripts are kept per project, in its sandbox home; the ones from before stay in `~/.omp`, where only `omp-unsandboxed` uses them. Keep the credentials out of the repo:
  - ChatGPT: run `/login openai-codex` in OMP, once in each project where you want that fallback.
  - Claude: keep the key in the keyring and read it in `~/.zshrc.local`, as [Keeping secrets](#keeping-secrets) shows, with `service anthropic` and `ANTHROPIC_API_KEY`. Don't also run `/login anthropic`, because a stored sign-in wins over the key.
  - Gemini: the same, with `service gemini` and `GEMINI_API_KEY`. On a machine that already has `config.yml`, add `google/gemini-4-neon` to `retry.fallbackChains.default` yourself.

## Divining the repository

Install the tools pinned in [mise.toml](mise.toml) with `mise trust && mise install`, run `pnpm install`, then run `./scripts/verify`.
It checks shell formatting and lint, Markdown and YAML formatting, and that every sigil draws from the Estate palette.
On x86_64 Linux with Nix, it also evaluates every host with `./scripts/check-flake`, and checks that `theme/palette.json` is still what Gildframe's `paint json` prints for the Estate palette; elsewhere CI does that for you.

After a change to the sandbox, run `./scripts/check-sandbox` on a dev machine.
It tries each way around the sandbox that [ADR-0013](docs/decisions/0013-sandbox-metadata-homes-sockets.md) lists, in throwaway repositories, and checks that ordinary git and OMP work still runs.
CI can't run it, because its runners restrict the user namespaces bubblewrap needs.

## What was checked, and what wasn't

CI evaluates every host against nixos-26.11, Home Manager release-26.11, the pinned Ryoku and the locked nix-cachyos-kernel, with no build.
It runs `nix flake check`, then evaluates each host's system derivation the way `nixos-rebuild` does, so an unfree package missing from `hallow.unfree`, a broken or insecure package, and a failed NixOS assertion all fail CI.
That second step evaluates every package each host installs, so it takes longer than `nix flake check` alone.

Not checked:

- **A full build.** Your first `nixos-rebuild` is the real test.
- **Hardware:** booting, running games, and that `estate-look` applies cleanly on first login. If it doesn't, run it by hand (`systemctl --user start estate-look`) and check `journalctl --user -u estate-look`.

## Documents

- [AGENTS.md](AGENTS.md): how work is done in this repository, for agents and people: version control, checks, and Hallow's rules.
- [CONTRIBUTING.md](CONTRIBUTING.md): how to contribute, in short.
- [docs/decisions/](docs/decisions/): the decision records, one per design decision, with the reasons and the alternatives.
- [CONVENTIONS.md](CONVENTIONS.md): Hallow's voice and vocabulary.
- [.assets/BRAND.md](.assets/BRAND.md): Hallow's room, glyph, and motif on the estate.
- [docs/helix-guide.md](docs/helix-guide.md) and [docs/ryoku-authoring.md](docs/ryoku-authoring.md): guides for working on the machine.

## License

Hallow is licensed under the [MIT License](LICENSE).
Every application it summons keeps its own license.
