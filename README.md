<img src=".assets/hallow-masthead.png" alt="Hallow: consecrated ground. Candles on an altar under a crescent moon." width="100%">

# 🕯️ Hallow

Hallow consecrates a **Ryoku (CachyOS edition)** workstation. It lays out a chosen set of CLI, TUI, and desktop applications and draws the Estate sigils (configuration) for the tools that wear them. Nothing crosses the threshold until you see it in the preview and say yes.

The [grimoire](catalog/) records every application and where it comes from. The [circles](profiles.json) group those applications so you can choose them together.

Hallow is a rite for a machine that already exists. It is not an OS installer and it is not a backup.

## The vocabulary

Hallow speaks in its own words, but every word has a plain meaning, and the plain flags always work.

| Hallow says  | It means                                        | Flag                           |
| ------------ | ----------------------------------------------- | ------------------------------ |
| the rite     | one run of `./setup.sh`                         |                                |
| circles      | profiles (`terminal` is the inner circle)       | `--circle` / `--profile`       |
| the grimoire | the catalog of applications                     | `--grimoire` / `--list`        |
| summon       | select specific catalog entries                 | `--summon` / `--only`          |
| banish       | exclude entries from the selection              | `--banish` / `--skip`          |
| strangers    | third-party sources                             |                                |
| invite       | approve a third-party source for this run       | `--invite` / `--trust`         |
| sigils       | managed configuration files                     |                                |
| scrying      | the read-only preview, or a read-only file diff | `--scry` / `--diff`            |
| bind         | apply the plan; the only way anything changes   | `--bind` / `--apply`           |
| inscribe     | write a reviewed plan to a file                 | `--inscribe` / `--plan-out`    |
| bind a plan  | apply an inscribed plan                         | `--bind-plan` / `--apply-plan` |
| divine       | read-only machine readiness                     | `--divine` / `--doctor`        |
| keep vigil   | read-only installation status                   | `--vigil` / `--status`         |
| old wards    | your existing files, which Hallow preserves     |                                |
| break a ward | approve replacing one exact conflicting file    | `--replace`                    |

Status words in the output (`INSTALLED`, `PLANNED`, `BLOCKED`, `UNCHANGED`, and the rest), JSON output, and exit codes stay plain so scripts can read them.

## Before the rite

Finish the normal Ryoku installation first. Run Hallow as your own user, **never with `sudo`**. Binding requires Ryoku on x86_64; scrying works on any machine. Hallow needs the Rust toolchain and the package managers Ryoku already provides; Ryoku ships `rust` in its base set, and `./setup.sh` builds Hallow on first use. If `cargo` is missing, it tells you to run `sudo pacman -S --needed rust` and stops. Read the grimoire and the preview before you bind anything.

Before the first binding on a new machine, walk through [the consecration](docs/machine-commissioning.md): storage, encryption, backups, and the decisions only you can make for that machine.

Coming from `vixygrey-linux-setup`? Hallow keeps its files in new places. See [moving from vixygrey](docs/migrating-from-vixygrey.md) before you bind on a machine the old setup already touched.

## The guided rite

In a terminal, run:

```sh
./setup.sh
```

With no arguments and a terminal attached, Hallow guides you through the rite:

1. **Choose your circles** by name or number, or enter `all`. Press Enter for `terminal` alone.
2. **Draw the sigils too?** Choose whether to deploy managed configuration files along with applications. The default is yes.
3. **Strangers at the threshold.** Each selected third-party source is shown, and you decide whether to invite it in **for this rite only**. The default is no. Turning away a required stranger can block the plan.
4. **Scrying, then binding.** Hallow prints a read-only preview of every action, then asks whether to bind it. The default is no; only an explicit yes changes anything. A blocked plan cannot be bound.

The rite asks one question per line. `./setup.sh --plain` asks for that plainly, even after Hallow gains a full-screen guided rite, which suits screen readers and small terminals. `--interactive` (`-i`) starts the guided rite with flags of your own, such as `--interactive --circle ai`, which skips the circle question.

The circles are `terminal`, `developer`, `cloud`, `security`, `desktop`, `ai`, and `other`. Begin with `terminal`, then widen the circle as you need. `other` holds entries outside the curated circles, including Podman and OMP. Choosing a circle selects applications; it never invites a stranger in on your behalf.

Old wards stay unbroken. An existing configuration file with different contents is preserved unless you separately approve its exact path for replacement, and symlinks are always protected. Hallow does not change your login shell, enable services, or import accounts and credentials. Applications already installed through a package manager are not upgraded behind your back.

For scripted rites, targeted selections, status, file replacement, the fixed desktop palette, and every other flag, see [the non-interactive rite](docs/non-interactive-commands.md).

## What Hallow summons

Circles draw from the [core](catalog/core.json) and [extended](catalog/extended.json) grimoires. A taste of each:

| Circle      | Examples                                                               |
| ----------- | ---------------------------------------------------------------------- |
| `terminal`  | Micro, Zellij, Atuin, glow, aerc, calcurse, lnav, duf, ncdu, Harlequin |
| `developer` | uv, pnpm, Prettier, Ruff, ShellCheck, delta, Posting, Zed              |
| `cloud`     | AWS CLI v2, Granted, AWS CDK, Session Manager plugin                   |
| `security`  | Trivy, Gitleaks, iamlive, ssh-audit, age                               |
| `desktop`   | LibreOffice, Obsidian, Bitwarden, Zed                                  |
| `ai`        | llama.cpp with Vulkan support, Hugging Face CLI                        |
| `other`     | Podman, OMP, rclone, Lazydocker, dive, hadolint, image tools           |

Ryoku already installs a comfortable command line (Git, GitHub CLI, Lazygit, Bat, eza, fd, fzf, ripgrep, zoxide, jq, btop, Fastfetch, Yazi, Starship, the Zsh plugins, mise, Rust, and ImageMagick), so the grimoire leaves those to Ryoku. If you uninstall one of them, Hallow won't quietly bring it back.

The grimoire names the exact packages, versions where the route allows pinning, installation routes, and which sources are strangers. Hallow draws from Arch/CachyOS packages, Flatpak, pinned vendor archives with verified checksums, and user-owned uv and pnpm tool installations. Nothing is built from the AUR. An invitation is not a security audit: look at a stranger before you let it in.

## The sigils

Hallow's appearance and shell files land in two places:

- Kitty and Yazi overrides go in Ryoku's `~/.config/ryoku/user_edits/`, so Ryoku's own active configs are never overwritten.
- Private Starship and Fastfetch configuration and the Zsh setup fragment go in `~/.config/hallow/`.

Palettes are also drawn for supported terminal tools and for OMP. The managed `.zshrc` is placed only when none exists or when you explicitly approve replacing yours; an existing shell setup remains yours to integrate. The OMP theme file is deployed but must be activated by hand in your OMP configuration.

The guided rite draws sigils but does not activate a Ryogami desktop theme, and Hallow never sets a wallpaper. Accounts, vaults, cloud credentials, and optional services such as Podman's socket remain your own work.

## Divining the repository

Install the development tools pinned in [mise.toml](mise.toml) and the project dependencies, then run `./scripts/verify`. The Rust toolchain is pinned in [rust-toolchain.toml](rust-toolchain.toml): rustup installs it on the first `cargo` command, and Ryoku's own `rust` package works too. `./scripts/verify` checks formatting, linting, and tests for both the Python rite and the Rust port, plus grimoire validation and read-only scrying.

## License

Hallow is licensed under the [MIT License](LICENSE). Every application it summons keeps its own license.
