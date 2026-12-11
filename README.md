# Vixygrey Linux Setup

A personal workstation setup for **Ryoku (CachyOS edition)**. It installs selected CLI, TUI, and desktop applications and deploys Dracula-Sakura configuration for supported tools. The checked-in [catalog](catalog/) lists each application and its source; [profiles.json](profiles.json) groups applications for selection.

## Before you start

Complete the normal Ryoku installation first. Run setup as your normal user, **not with `sudo`**. Applying changes requires Ryoku on x86_64; preview is available on other machines. The installer uses Python 3.11+ and the package managers provided by Ryoku. Review the catalog and the plan before applying. This is not an OS installer or a backup solution.

Before the first apply, follow the [machine commissioning runbook](docs/machine-commissioning.md) for storage, encryption, backups, and machine-specific decisions.

## Guided setup

In a terminal, run:

```sh
./setup.sh
```

With no arguments and a terminal attached, this starts the interactive guide. The guide:

1. Lets you choose profiles by name or number, or enter `all`. Press Enter for `base` alone.
2. Asks whether to deploy managed configuration files as well as applications. The default is yes.
3. Shows each selected third-party source and asks whether to trust it **for this run**. The default is no. Declining a required source can block the plan.
4. Prints a read-only preview of the selected actions, then asks whether to apply them. The default is no; only an explicit yes applies changes. A blocked plan cannot be applied.

The available profiles are `base`, `terminal`, `developer`, `cloud`, `security`, `desktop`, `ai`, and `other`. Start with `base`, then add the areas you need. `other` contains entries outside the curated domain profiles, including Podman and OMP. A profile selects applications but does not automatically approve third-party sources.

An existing configuration file with different contents is preserved unless you separately approve its exact path for replacement. Symlinks remain protected. Setup does not change your login shell, enable services, or import accounts and credentials. Applications already installed through package managers are not automatically upgraded.

For scripts, targeted selections, status reports, file replacement, desktop activation, and other flags, see [Non-interactive commands](docs/non-interactive-commands.md).

## Applications and settings

Profiles draw from the [core](catalog/core.json) and [extended](catalog/extended.json) catalogs. Representative selections include:

| Profile     | Examples                                                                                |
| ----------- | --------------------------------------------------------------------------------------- |
| `base`      | Helix, Micro, Git, Bat, eza, ripgrep, fd, jq, Starship, zoxide, fzf                     |
| `terminal`  | btop, Fastfetch, Yazi, Zellij, VisiData, Atuin, glow, aerc, lnav                        |
| `developer` | direnv, mise, uv, Rust, Ruff, GitHub CLI, Lazygit, Posting, Zed, Kiro                   |
| `cloud`     | AWS CLI, Granted, kubectl, Helm, k9s, OpenTofu                                          |
| `security`  | Trivy, Gitleaks, cosign, Checkov, pass, age                                             |
| `desktop`   | LibreOffice, Obsidian, Bitwarden, Thunderbird, Syncthing, Zed, Dracula-Sakura wallpaper |
| `ai`        | llama.cpp with Vulkan support, Hugging Face CLI                                         |
| `other`     | Podman, OMP, rclone, Lazydocker, image and development utilities                        |

The catalog specifies the exact packages, versions where supported, installation routes, and source approvals. It uses Arch/CachyOS packages, AUR, Flatpak, pinned vendor archives, and user-owned tool installations. Third-party approval is not a security audit: review sources before accepting them.

Managed appearance and shell files include Kitty and Yazi overrides in Ryoku's `~/.config/ryoku/user_edits/`, private Starship and Fastfetch configuration in `~/.config/vixygrey/`, a Zsh setup fragment, and palettes for supported terminal tools and OMP. Ryoku's active configs are not overwritten. The managed `.zshrc` is installed only when absent or explicitly approved for replacement; an existing shell setup remains yours to integrate. The OMP theme file is deployed but must be activated manually in your OMP configuration.

The guided setup deploys configuration files but does not activate a Ryogami desktop theme or wallpaper. Accounts, vaults, cloud credentials, and optional services such as Syncthing or Podman's socket remain manual setup steps.

## Development verification

Install the development tools pinned by [mise.toml](mise.toml) and the project dependencies, then run `./scripts/verify`. The check covers formatting, linting, the safety tests, catalog validation, and read-only previews.

## License

This repository is licensed under the [MIT License](LICENSE). Third-party applications retain their own licenses.
