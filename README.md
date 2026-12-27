<img src=".assets/hallow-masthead.jpeg" alt="hallow, consecrated ground: a Ryoku on NixOS machine, consecrated in one flake. Five candles burn on a Gothic stone altar marked with a crimson pentagram, under a crescent moon and falling petals." width="100%">

# 🕯️ Hallow

Hallow consecrates a **CachyOS** machine.
`./install` adds Hallow's packages, system files and sigils (configuration files) over Ryoku's desktop, dressed in Estate, with the applications your host chooses.
Nothing changes until you run it, and `./install --dry-run` shows you what will change first.

> **Status: working.** `./install` has set up `dev-laptop` once, and the desktop it builds on moves from Ryoku to CachyOS's own Hyprland and Noctalia edition in #375.
> Until that lands, [docs/dev-laptop-reinstall.md](docs/dev-laptop-reinstall.md) is the only guide to running it.
> CI runs `./install` against stand-in commands, but nothing installs a host in CI, so a change is only proven on a machine.

Three hosts, each a file in `hosts/`:

| Host          | What it gets                                                                                             |
| :------------ | :------------------------------------------------------------------------------------------------------- |
| `gaming`      | The `terminal`, `desktop` and `gaming` circles                                                           |
| `dev-desktop` | The Framework Desktop (Ryzen AI Max 300): every circle but `gaming`, and up to 48 GiB of RAM for the GPU |
| `dev-laptop`  | The Framework Laptop 13 (Ryzen AI 300): the same as `dev-desktop`                                        |

## The circles

The applications come in circles, which a host turns on in `hosts/<host>.conf` (`HALLOW_CIRCLES`).
Each circle's packages are listed in `packages/<circle>.txt`, its AUR packages in `packages/aur/<circle>.txt`, and the ones Hallow builds itself in `packages/pkgbuilds/<circle>.txt` ([package-sources](docs/decisions/package-sources.md)).

| Circle      | What it summons                                                                                                                                                                                                                                                                                                                         |
| ----------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `terminal`  | vivid, ouch, Atuin, glow, eilmeldung, aria2, duf, aerc, ncdu, lnav, Nerdlog, jless, bandwhich, tealdeer (`tldr`), procs, systemctl-tui, termscp                                                                                                                                                                                         |
| `desktop`   | LibreOffice, Bitwarden                                                                                                                                                                                                                                                                                                                  |
| `developer` | uv, xh, mkcert, pnpm, Prettier, ESLint, stylelint, Ruff, ShellCheck, shfmt, pre-commit, gitleaks, ast-grep, serpl, Biome, bacon, delta, gh, Posting, d2, mermaid-cli, gitlogue, yq, TypeScript, rustup, hyperfine, just, tokei, Docker, Quickemu, ungoogled-chromium, `sandbox` (runs untrusted builds where they see only the project) |
| `cloud`     | AWS CLI v2, Granted, AWS CDK CLI, Session Manager plugin, stu (S3), e1s (ECS)                                                                                                                                                                                                                                                           |
| `security`  | Trivy, gitleaks, ssh-audit, age, libfido2 (`fido2-token`), ClamAV                                                                                                                                                                                                                                                                       |
| `ai`        | llama.cpp with Vulkan, serving Mistral Small 3.2 and Inkling 2 Mini on `127.0.0.1:8080`; the Hugging Face CLI (`hf`)                                                                                                                                                                                                                    |
| `gaming`    | Heroic, ProtonUp-Qt, Proton-GE                                                                                                                                                                                                                                                                                                          |
| `other`     | rootless Podman and podman-compose, OMP (sandboxed; `omp-unsandboxed` outside), rsync, rclone, watchexec, Trippy, doggo, nmap, Lazydocker, dive, hadolint, actionlint, typos, oxipng, jpegoptim, caligula                                                                                                                               |

Every host also gets Helix, your editor, and Linux Libertine, the Estate serif (`packages/base.txt`).
Ryoku already installs the everyday tools, such as eza, bat, fzf, zoxide, ripgrep, fd, btop, yazi, Fastfetch, Starship, kitty and mise, so the circles leave those out; each list's comments say what Ryoku covers.

Accounts, vaults, cloud credentials and keys stay your own work: Hallow installs the tools and draws their sigils, nothing more.

## Who owns what

- **Ryoku owns the desktop** and `~/.config/ryoku`; Hallow places only what Ryoku's own mechanisms don't cover, each file the way Ryoku takes it for its kind ([desktop](docs/decisions/desktop.md), [design/desktop.md](docs/design/desktop.md)).
- **Every colour comes from `theme/palette.json`** ([palette](docs/decisions/palette.md)). The Estate colours become a Ryoku colour theme, and the Estate rice carries the fonts, the window look and Hallow's Fastfetch readout. Hallow's hand-drawn Estate sigils for kitty, Starship, btop, yazi, bat, Helix, vivid (`LS_COLORS`), Lazydocker, Trippy and OMP draw from it too.
- **Network and system hardening** comes from the files in `system/base/`, so every host gets it: a default-deny inbound firewall in Hallow's own nftables table, with the container bridges trusted and LocalSend's port open, the kernel and sysctl hardening set, and journald and coredump caps ([host-hardening](docs/decisions/host-hardening.md)).
- **`./install` keeps lists** of the files it placed, in `/var/lib/hallow/manifest` and `~/.local/state/hallow/manifest`, and removes one Hallow stops shipping.
- **Your own shell settings** go in `~/.config/zsh/user.zsh`, Ryoku's file for them, which Hallow never writes.

## Layout

```
install                   the installer: ./install --dry-run, then ./install
lib/                      the installer's parts: checks, hosts, packages, system files, kernel line, desktop
hosts/<host>.conf         each host's circles and GPU memory limit
packages/                 each circle's package lists: repositories, AUR, and Hallow's own builds
pkgbuilds/                Hallow's own PKGBUILDs, pinned to an upstream release by sha256
system/                   the system files, by circle, as they land under /
dotfiles/                 the sigils, as the files each tool reads
ryoku/                    the files Hallow gives Ryoku: the Estate rice, and forks of Ryoku's own files
pkgs/sandbox.sh           the sandbox command
theme/palette.json        Estate's colours, generated from Gildframe's estate.kdl
theme/gildframe.rev       the Gildframe commit that checks them
docs/helix-guide.md       a Helix reference, also placed on your Desktop
scripts/                  ./scripts/verify and the checks it runs
```

## Installing and updating

[docs/dev-laptop-reinstall.md](docs/dev-laptop-reinstall.md) is the guide for now: install CachyOS, clone Hallow, read the plan with `./install --dry-run`, then run `./install`.
#375 rewrites it for CachyOS's Hyprland and Noctalia edition.

To take Hallow's later changes, pull, scry first, then apply:

```sh
git pull --rebase
./install --dry-run   # scry first: shows what changes, and changes nothing
./install             # shows the plan again, and asks before changing anything
```

`./install` never upgrades the system, and refuses to run while updates are pending: update with `sudo pacman -Syu` and `ryoku update` first, and reboot if the kernel changed.
If an update breaks something, CachyOS's snapshots, in Limine's boot menu, take you back.

## Keeping secrets

Code that runs as you, such as a poisoned package or a tricked coding agent, can read every file you can, and send it anywhere.
Hallow never creates, reads or writes your keys and tokens, but it sets each machine up so they needn't sit in plain files (#286).
GNOME Keyring encrypts what it holds at rest, and `./install` sets it to unlock with your login password.

**SSH keys.** Best is a key that lives on a hardware security key (FIDO2), so a copied key file is useless without the device, your PIN and a touch:

```sh
fido2-token -L                                   # find the security key
fido2-token -S /dev/hidraw0                      # set its PIN once, if it has none (use the path -L printed)
ssh-keygen -t ed25519-sk -O resident -O verify-required -C "$(id -un)@$(hostname)"
```

Without one, use an ed25519 key with a passphrase, and add it to an SSH agent once a session with `ssh-add`, so you type the passphrase once.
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
- For API keys a tool reads from the environment, such as OMP's, store each once in the keyring, and read it in `~/.config/zsh/user.zsh` instead of writing it there:

  ```sh
  secret-tool store --label="Anthropic API key" service anthropic       # paste the key at the prompt
  echo 'export ANTHROPIC_API_KEY="$(secret-tool lookup service anthropic)"' >> ~/.config/zsh/user.zsh
  ```

  The file then holds no secret, and the key stays encrypted at rest. Code running as you while the keyring is unlocked can still ask for it, so this narrows the risk rather than ending it.

## Things to decide

- **Docker** runs on the dev machines, started when something first uses it. It needs `sudo` unless you join the `docker` group (see the comment in `packages/developer.txt` for why that's off by default).
- **ungoogled-chromium** is on the dev machines for testing what Chrome users see, without Google's background calls. It has no Web Store, so extensions install by hand (see ungoogled-chromium's FAQ).
- **GPU memory on the dev machines.** Each sets `HALLOW_GTT_GIB=48` in its `hosts/<host>.conf`, which puts `ttm.pages_limit` and `ttm.page_pool_size` on Hallow's kernel line, so the GPU may map up to 48 GiB of the 64 GB for local models. That's a ceiling, not a reservation. Memory the firmware sets aside as dedicated VRAM (the UMA frame buffer, set in the BIOS) comes out of the RAM Linux sees, before any of this applies. Keep it small and let the GTT limit do the work. Check after boot with `cat /proc/cmdline`.
- **Local models** live in `~/models`. At login the `llama-models` service fetches any that are missing (about 34 GB the first time; follow it with `journalctl --user -fu llama-models`). `llama-server` starts without waiting for that, and serves them on `127.0.0.1:8080` as they arrive, loading one at a time as requests name them. The models and their pinned revisions are in `system/ai/usr/local/bin/hallow-fetch-models`, the presets in `dotfiles/.config/llama.cpp/models.ini`. llama.cpp comes from Hallow's own PKGBUILD, `pkgbuilds/llama.cpp-vulkan`, so it's new enough for Inkling 2.
- **Docker and Podman** both run on the dev machines. Podman is rootless, with Docker compatibility off, so `docker` always means Docker and `podman` always means Podman.
- **Package installs wait a week** on the dev machines (#286). pnpm, npm and uv refuse package versions published less than 7 days ago, so a poisoned release is usually caught and pulled before it reaches you, and none of them runs a package's own code while installing: pnpm blocks dependencies' build scripts (allow one by name with `allowBuilds` in a project's `pnpm-workspace.yaml`), npm runs no install scripts, and uv installs only prebuilt wheels. The cost is that an urgent fix needs a deliberate exception: for pnpm, the package under `minimumReleaseAgeExclude` in the project's `pnpm-workspace.yaml`; for npm, `--min-release-age=0` or `--ignore-scripts=false` on that one command; for uv, `--exclude-newer` on that command, or a project's own `no-build = false`. A project whose `mise.toml` pins an older pnpm or npm without these settings doesn't get them. pnpm always runs the version pacman installs, never a downloaded one: when a project pins another, pnpm prints a warning and carries on (#299), and it doesn't offer `pnpm self-update` (#305). pnpm's and uv's settings are Hallow's files (`~/.config/pnpm/config.yaml` and `~/.config/uv/uv.toml`), so change them in `dotfiles/.config/`; npm's are environment variables, in `~/.config/environment.d/hallow-developer.conf`, so `~/.npmrc` stays yours, for `npm login`. On `dev-laptop` under Ryoku, those variables reached systemd's user manager but not the terminal, so npm's two settings weren't in effect there; #375 settles where they go.
- **OMP runs in a sandbox** on the dev machines ([sandbox](docs/decisions/sandbox.md)). It sees the project it's started in, read-write, and, read-only, your global OMP settings and instructions (`config.yml`, `models.yml`, `APPEND_SYSTEM.md`, `AGENTS.md`, `themes`, `skills` and `extensions` in `~/.omp/agent`), and nothing else of yours: no `~/.ssh`, `~/.aws`, browser profiles, tokens, keyring or SSH agent, so a tricked agent has none of them to read or send. `sandbox COMMAND` does the same for anything else you don't trust, such as `sandbox pnpm install` in a new project. `sandbox --socket PATH COMMAND` also shows that one command one Unix socket of yours, and with it everything the socket's server offers; it refuses the sockets the sandbox always hides, such as the SSH agent's, the keyring's and Briarcrypt's. Each project gets a sandbox home of its own, in `~/.local/share/sandbox/homes`, so one project's caches never reach another's; a folder of repositories, such as `~/Projects`, counts as one project when you start there. Each home downloads its own caches, and nothing removes old ones: delete a project's folder there when you're done with it. Run `sandbox --check` once on each machine: it lists what the sandbox hides, and fails if any of it is visible. The cost: commits made inside aren't signed and can't be pushed. For those, and for cloud commands, run `omp-unsandboxed`, deliberately. git's own files are guarded, because a diff doesn't show them and git runs commands they name: inside, `.git/config` and `.git/hooks` are read-only, so adding a remote, setting an upstream or renaming a branch fails there (`git switch -c NAME --no-track origin/main` works). What can't be made read-only, such as a new repository in a subfolder, is compared when the command ends: `sandbox` names each change and exits 1, and changes nothing back. A tool that creates a repository on purpose is named too, and so is a change you make outside meanwhile. The report comes at the end, so until then don't run git in that project outside the sandbox; a prompt that shows git status runs git too. Any other agent CLI you install runs as you, with everything you can read, unless you start it with `sandbox`. #376 changes this: agents will run with their own sandboxes, and `sandbox` stays for untrusted builds.
- **Outbound traffic is open.** The firewall denies what comes in, not what goes out, and Hallow doesn't run OpenSnitch, a firewall that asks about each program's outbound connections, because it would ask for each one ([host-hardening](docs/decisions/host-hardening.md)). Code you run outside the sandbox can send anything you can read.
- **ClamAV scans where malware usually lands, weekly, on the dev machines** (the `security` circle, #286), at noon on Sundays, or at the next start if the machine was off; `gaming` has none. It covers `~/Downloads`; `~/.local/bin`, which is on PATH; what runs at login (`~/.config/autostart`, `~/.config/systemd/user`); launcher entries (`~/.local/share/applications`); the sandbox's homes, where untrusted builds write; and `/tmp`, `/var/tmp` and `/dev/shm`, which anyone can write to. `/tmp` and `/dev/shm` empty at each restart, so it only sees what's there at the time. It doesn't scan the rest of your home, such as a project's `node_modules`. The list is in `system/security/usr/local/lib/hallow/clamdscan`. It scans regular files only, so the sockets programs keep in `/tmp` aren't reported as errors (#298). It finds known malware by signature, checked for updates every two hours, and nothing it hasn't seen before. It reports to the journal and doesn't delete or move anything: read the last scan with `journalctl -u 'hallow-clamdscan@*' -n 50`. A finding marks the scan failed, and so does a real error; the journal says which. The cost is memory: the daemon keeps every signature loaded, about 980 MB measured on `dev-laptop` when it ran NixOS, and briefly holds two copies while new ones load; `systemctl status clamav-daemon` shows it on your machine.
- **OMP runs on the local models**, falling back to GPT, then Claude, then Gemini, when llama-server can't answer. `./install` places `~/.omp/agent/models.yml` and `APPEND_SYSTEM.md`. `APPEND_SYSTEM.md` makes Mermaid OMP's diagram tool, rendered with `mmdc`. `config.yml` is written once, only if it doesn't exist yet, with the model roles, the fallbacks and the Estate theme. It makes OMP ask before each command it runs, while its edits to the project go ahead (`tools.approvalMode: write`); OMP's own default approves every tool call. It also turns off the tools Hallow doesn't use: Python and JavaScript eval, browser automation and the debugger. On a machine that already has `config.yml`, set these yourself with `omp-unsandboxed config set`: `tools.approvalMode write`, `eval.py false`, `eval.js false`, `browser.enabled false` and `debug.enabled false`. It also turns off OMP's first-run setup wizard, whose theme page would replace Estate (#322); `omp-unsandboxed setup` still opens it. After that it's OMP's, so later changes to `dotfiles/.omp/agent/config.yml` won't reach a machine that already has one. Sandboxed OMP can read it but not change it, so saving a choice in `/settings` or `/model` fails there: save it in `omp-unsandboxed`, and every project gets it. Sign-ins, prompt history and transcripts are kept per project, in its sandbox home. Keep the credentials out of the repo:
  - ChatGPT: run `/login openai-codex` in OMP, once in each project where you want that fallback.
  - Claude: keep the key in the keyring and read it in `~/.config/zsh/user.zsh`, as [Keeping secrets](#keeping-secrets) shows, with `service anthropic` and `ANTHROPIC_API_KEY`. Don't also run `/login anthropic`, because a stored sign-in wins over the key.
  - Gemini: the same, with `service gemini` and `GEMINI_API_KEY`. On a machine that already has `config.yml`, add `google/gemini-4-neon` to `retry.fallbackChains.default` yourself.

## Divining the repository

Install the tools pinned in [mise.toml](mise.toml) with `mise trust && mise install`, run `pnpm install`, then run `./scripts/verify`.
It checks shell formatting and lint, Markdown and YAML formatting, and that every sigil draws from the Estate palette, and runs `./scripts/check-install`, which tests `./install` against stand-in commands.
`./scripts/check-gildframe` checks that `theme/palette.json` is still what Gildframe's `paint json` prints for the Estate palette; it needs git and rustup, and CI runs it for you.

After a change to the sandbox, run `./scripts/check-sandbox` on a dev machine.
It tries each way around the sandbox that [design/sandbox.md](docs/design/sandbox.md#what-it-guards-against) lists, in throwaway repositories, and checks that ordinary git and OMP work still runs.
CI can't run it, because its runners restrict the user namespaces bubblewrap needs.

## What was checked, and what wasn't

On every pull request, CI runs `./scripts/verify`, checks the system files with `nft` and systemd in an Arch Linux container, and builds Gildframe to check the palette.
Its Packages workflow checks that every listed package exists in its repository or the AUR, and builds each of Hallow's PKGBUILDs from its pinned sha256, when a list changes and weekly.

Not checked:

- **A real install.** `./install` has run on `dev-laptop` once; [docs/dev-laptop-reinstall.md](docs/dev-laptop-reinstall.md) lists what that run checks.
- **Hardware:** booting with Hallow's kernel line, suspend, and running games.

## Documents

- [AGENTS.md](AGENTS.md): how work is done in this repository, for agents and people: version control, checks, and Hallow's rules.
- [CONTRIBUTING.md](CONTRIBUTING.md): how to contribute, in short.
- [docs/decisions/](docs/decisions/): the decision records, one per design decision, with the reasons and the alternatives.
- [docs/design/](docs/design/README.md): the detail each decision record points to.
- [CONVENTIONS.md](CONVENTIONS.md): Hallow's voice and vocabulary.
- [.assets/BRAND.md](.assets/BRAND.md): Hallow's room, glyph, and motif on the estate.
- [docs/helix-guide.md](docs/helix-guide.md): a Helix reference for working on the machine.

## License

Hallow is licensed under the [MIT License](LICENSE).
Every application it summons keeps its own license.
