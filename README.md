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
Ryoku follows its own stable lane, with its own pinned package set.

## The circles

The applications come in circles, one toggle each (`hallow.circles.<name>.enable`), set per host in `hosts/<host>/default.nix`.
`terminal` and `desktop` are on every host; the rest are on the two dev machines.

| Circle      | What it summons                                                                                                                                                                                                                                                                              |
| ----------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `terminal`  | Helix (your editor), vivid, ouch, Atuin, glow, eilmeldung, Zellij, aria2, duf, Harlequin, aerc, calcurse, ncdu, lnav, Nerdlog, jless, bandwhich                                                                                                                                              |
| `desktop`   | LibreOffice, calibre, Bitwarden, Obsidian                                                                                                                                                                                                                                                    |
| `developer` | uv, xh, mkcert, pnpm, Prettier, ESLint, stylelint, Ruff, ShellCheck, shfmt, pre-commit, gitleaks, ast-grep, delta, Posting, d2, mermaid-cli, gitlogue, yq, lazygit, TypeScript, rustup, Jujutsu with the `jj push` alias (scans for secrets before pushing), jjui, Croft, ungoogled-chromium |
| `cloud`     | AWS CLI v2, Granted, AWS CDK CLI, Session Manager plugin                                                                                                                                                                                                                                     |
| `security`  | Trivy, Gitleaks, iamlive, ssh-audit, age                                                                                                                                                                                                                                                     |
| `ai`        | llama.cpp with Vulkan, serving Mistral Small 3.2 and Inkling 2 Mini on `127.0.0.1:8080`; the Hugging Face CLI (`hf`)                                                                                                                                                                         |
| `other`     | rootless Podman and podman-compose, OMP, herdr (with its OMP integration and skill), rsync, rclone, watchexec, Trippy, doggo, nmap, Lazydocker, dive, hadolint, actionlint, typos, oxipng, jpegoptim, caligula                                                                               |

Ryoku already brings Starship, Fastfetch, yazi, bat, eza, fzf, zoxide and mise, so the circles leave those to Ryoku.
Everything comes from nixpkgs except iamlive and Croft, which nixpkgs lacks: `pkgs/` pins each to its upstream release by sha256.
Only Obsidian, Steam, and Ryoku's Apple cursor theme are unfree, and each is allowed by name through `hallow.unfree`.

Accounts, vaults, cloud credentials and keys stay your own work: Hallow installs the tools and draws their sigils, nothing more.

## Who owns what

- **Ryoku** owns the desktop: compositors, shell, bars, launcher, Hub, lock screen, SDDM theme, and app theming through matugen. It also owns `~/.config/ryoku`; its module refuses Home Manager files there, except under `~/.config/ryoku/user_edits/`.
- **Ryoku materializes its own configs** into `~/.config` at every login. Where it ships a file Hallow also wants (`starship.toml`, `fastfetch/config.jsonc`, `yazi/yazi.toml`, `btop/btop.conf`), Hallow's version goes into `~/.config/ryoku/user_edits/`, which Ryoku lays on top last. Hallow never writes those paths directly, so the two never fight. A change there reaches `~/.config` at the next login, or right away with `systemctl --user restart ryoku-materialize`.
- **This flake** adds Estate on top, without touching Ryoku's files:
  - the Estate colour theme, as a Ryoku user theme (`~/.local/share/ryoku/themes/estate/`);
  - the Estate rice: fonts, Hyprland window look, and the lock screen choice;
  - a login service, `estate-look`, that installs and applies the rice, then selects the theme, whenever either changes. Hub tweaks between rebuilds are left alone;
  - Hallow's hand-drawn Estate sigils for Kitty, Fastfetch, btop, yazi, bat, Helix, Zellij, vivid (`LS_COLORS`), lazygit, Lazydocker, Trippy, Jujutsu, jjui, Croft, OMP and herdr. Fastfetch uses a compact NixOS logo in Estate colours, icon-and-label system, desktop and hardware rows, and GPU memory usage when reported. Where matugen also themes an app, Hallow's sigil wins.
- **Your own settings** go in `~/.zshrc.local`, which Home Manager never touches.

## Layout

```
flake.nix                 hosts and inputs; set your login name here (`user`)
theme/palette.json        Estate's colours: the one source of truth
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

1. Install NixOS 26.11 from the ISO, as usual. Note the `system.stateVersion` the installer writes in `/etc/nixos/configuration.nix`.
2. Get this flake onto the machine at `~/nixos-config`, the path `nh` and Ryoku's updater expect:

   ```sh
   nix-shell -p git --run 'git clone https://github.com/vixygrey/hallow ~/nixos-config'
   cd ~/nixos-config
   ```

3. Replace the placeholder hardware file with the real one (`gaming`, `dev-desktop` or `dev-laptop`):

   ```sh
   cp /etc/nixos/hardware-configuration.nix hosts/gaming/hardware-configuration.nix
   ```

4. Check `user` in `flake.nix` and `system.stateVersion` in `hosts/<host>/default.nix`. Use the installer's value: it is not the version you run, and it never changes.
5. Build and switch. On the gaming rig, the extra flags let this first build download the CachyOS kernel instead of compiling it; later builds read the cache from the config.

   ```sh
   sudo nixos-rebuild switch --flake .#gaming \
     --option extra-substituters https://cache.lantian.pub/lantian \
     --option extra-trusted-public-keys lantian:WVGO7vsRMSEN+h7Lp7kv6SAmrkEXgUGbbXm7jMDjBuQ=
   ```

   The dev machines need no extra flags: `sudo nixos-rebuild switch --flake .#dev-desktop` (or `.#dev-laptop`).
   After that, `nh os switch` picks the host by its hostname.

6. Reboot. At the login screen, pick **Ryoku (Hyprland)** for the desktop, or **Steam** for a SteamOS-like session on the gaming rig. On the first desktop login, `estate-look` applies Estate. Commit `flake.lock`.

If Home Manager finds a file of yours where it wants to place a sigil, it moves yours aside with a `.pre-hm` suffix rather than overwriting it.

After that:

```sh
nh os switch        # scry first: shows what changes, then asks before switching
nix flake update    # newer packages within 26.11, and Ryoku's latest stable
ryoku update        # or let Ryoku advance just its own input
```

If an update breaks something, pick the previous generation from the boot menu.

## Things to decide

- **Ryoku's optional apps** are set per host: the gaming rig drops Docker, VM tools, openrgb, songrec and upscale; the dev machines keep Docker and VM tools and drops the gaming tools. Docker needs `sudo` unless you join the `docker` group (see the comment in `modules/dev.nix` for why that's off by default).
- **ungoogled-chromium** is on the dev machines for testing what Chrome users see, without Google's background calls. Zen stays the default browser, and a policy stops Chromium asking to replace it. It has no Web Store, so extensions install by hand (see ungoogled-chromium's FAQ).
- **Zen follows Estate** through Ryoku's palette bridge extension, which `home/zen.nix` force-installs. The bridge's service is off until you enable it once in Ryogami, Settings, Integrations.
- **UI font.** The rice sets JetBrainsMono for both the UI and the terminal. Ryoku's own UI default is Space Grotesk. See `docs/ryoku-authoring.md`.
- **Fastfetch** is Ryoku's: its own config, themed by matugen and edited in the Hub.
- **GPU memory on the dev machines.** Each sets `hallow.circles.ai.gttGiB = 48`, so the GPU may map up to 48 GiB of the 64 GB for local models. That's a ceiling, not a reservation. Memory the firmware sets aside as dedicated VRAM (the UMA frame buffer, set in the BIOS) comes out of the RAM Linux sees, before any of this applies. Keep it small and let the GTT limit do the work. Check after boot with `cat /proc/cmdline`.
- **Local models** live in `~/models`, not the Nix store. At login the `llama-models` service fetches any that are missing (about 34 GB the first time; follow it with `journalctl --user -fu llama-models`). Then `llama-server` serves them on `127.0.0.1:8080`, loading one at a time as requests name them. The models and their pinned revisions are in `modules/circles/ai.nix`, the presets in `dotfiles/.config/llama.cpp/models.ini`. llama.cpp comes from nixos-unstable, because 26.11's is too old for Inkling 2.
- **Docker and Podman** both run on the dev machines. Podman is rootless, with Docker compatibility off, so `docker` always means Docker and `podman` always means Podman.
- **gh** isn't in any circle, but Ryoku's base set still installs it.
- **Croft wears Estate** through a theme-only extension in `~/.config/croft/extensions/theme-estate/`. The first switch selects it by writing `~/.config/croft/config.json`, only if that file doesn't exist yet. After that the file is Croft's, and its theme picker is yours. On a machine where Croft already has a config, pick **Estate** once in Croft's theme picker. Disable the extension in Croft's Extensions view rather than uninstalling it: Home Manager owns its file.
- **Croft releases often.** To update it, change `version` and `hash` in `pkgs/croft.nix` together, from the release's `SHA256SUMS`.
- **OMP runs on the local models**, falling back to GPT, then Claude, then Gemini, when llama-server can't answer. `~/.omp/agent/models.yml` and `APPEND_SYSTEM.md` are Home Manager's. `APPEND_SYSTEM.md` makes Mermaid OMP's diagram tool, rendered with `mmdc`. `config.yml` is written once, only if it doesn't exist yet, with the model roles, the fallbacks and the Estate theme. After that it's OMP's, so `/settings` and `/model` keep working, but later changes to `dotfiles/.omp/agent/config.yml` won't reach a machine that already has one. Sign in once on each machine, and keep the credentials out of the repo:
  - ChatGPT: run `/login openai-codex` in OMP.
  - Claude: put `export ANTHROPIC_API_KEY=...` in `~/.zshrc.local`, and don't also run `/login anthropic`, because a stored sign-in wins over the key.
  - Gemini: put `export GEMINI_API_KEY=...` in `~/.zshrc.local`. On a machine that already has `config.yml`, add `google/gemini-4-neon` to `retry.fallbackChains.default` yourself.

## Divining the repository

Install the tools pinned in [mise.toml](mise.toml) with `mise trust && mise install`, run `pnpm install`, then run `./scripts/verify`.
It checks shell formatting and lint, Markdown and YAML formatting, and that every sigil draws from the Estate palette.
On x86_64 Linux with Nix, it also evaluates both hosts with `nix flake check`; elsewhere CI does that for you.

## What was checked, and what wasn't

CI evaluates both hosts against nixos-26.11, Home Manager release-26.11, Ryoku's stable lane and the current nix-cachyos-kernel, with no build.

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
