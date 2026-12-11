# Non-interactive commands

Run `./setup.sh` with an explicit non-interactive flag, or with no arguments when stdin or stdout is not a terminal. Without `--apply` or `--apply-plan`, planning is read-only. **Never run setup itself with `sudo`**. Applying requires a non-root user on Ryoku (CachyOS edition) x86_64; the installer may invoke `sudo pacman` for selected packages. Complete the [machine commissioning runbook](machine-commissioning.md) before the first apply.

For the default terminal guide, see the [README](../README.md). `./setup.sh --help` provides the current option syntax.

## Selection and previews

Without a selection flag, non-interactive planning selects the full catalog and managed files; it does **not** default to the interactive guide's `base` profile. Review the preview and narrow the selection before applying.

| Option                  | Effect                                                                                                      |
| ----------------------- | ----------------------------------------------------------------------------------------------------------- |
| `--profile NAME[,NAME]` | Select checked-in profiles: `base`, `terminal`, `developer`, `cloud`, `security`, `desktop`, `ai`, `other`. |
| `--only ID[,ID]`        | Select catalog IDs or aliases, optionally alongside a profile.                                              |
| `--skip ID[,ID]`        | Exclude selected entries; exclusion wins over inclusion.                                                    |
| `--apps-only`           | Plan applications without managed configuration files.                                                      |
| `--theme-only`          | Plan managed files without applications; cannot use application selection flags.                            |
| `--trust ID[,ID]`       | Approve named third-party sources for this invocation. Selection alone never grants trust.                  |
| `--format json`         | Print machine-readable output instead of text.                                                              |
| `--quiet`               | Omit already-satisfied `INSTALLED`/`UNCHANGED` lines in text previews.                                      |
| `--apply`               | Apply the reviewed selection explicitly; without it, only preview.                                          |

Selection and approval flags accept comma-separated values and can be repeated. An unapproved required third-party source blocks the plan; there is no trust-all or ignore-errors option. A blocker prevents application from starting. Existing different home files are preserved, not overwritten.

```sh
./setup.sh --apps-only --profile base
./setup.sh --apps-only --profile base,terminal --skip btop
./setup.sh --apps-only --only omp,posting --trust omp,posting
# Only after reviewing that preview:
./setup.sh --apps-only --only omp,posting --trust omp,posting --apply
```

`--list` prints catalog IDs, methods, sources, notes, and profile memberships. It accepts selection flags and `--format json`:

```sh
./setup.sh --list --profile base
./setup.sh --list --only omp,posting --format json
```

`--validate-catalog` validates the checked-in catalog without planning. `--completion bash` and `--completion zsh` print shell completion scripts for flags, IDs, and profiles without installing them. `--help` displays the built-in option reference.

## Status and readiness

`--status` reports selected application and managed-file state without writing to your home; use `--format json` for structured status. `--doctor` reports OS, architecture, package managers, Ryogami, Vulkan, and disk-space readiness. Neither mode installs or repairs anything, and neither combines with apply, replacement, or desktop activation.

```sh
./setup.sh --status --apps-only --only omp --trust omp --format json
./setup.sh --doctor --format json
```

## Saved review plans

`--plan-out FILE` writes a new JSON artifact at an explicitly chosen path; request `--format json` to review the same structured plan. `--apply-plan FILE` applies a reviewed artifact without repeating selection or approval flags. It checks the schema, catalog digest, and selection intent, then re-plans under the setup lock rather than executing saved actions verbatim. Catalog or profile edits invalidate saved plans; regenerate them. Mutable filesystem and package state is rechecked on apply.

```sh
./setup.sh --apps-only --profile base --format json --plan-out base-plan.json
./setup.sh --apply-plan base-plan.json
```

Plan files can include local conflict metadata; review them before sharing. `--apply-plan` is an application mode and does not accept extra selection or approval flags.

## Files, replacement, and appearance

`--diff RELATIVE_PATH` compares one exactly selected managed text file with the proposed version, without changing it. Repeat the flag for more paths. Only suitable printable UTF-8 managed files are eligible, with size limits; symlinks and binary data are refused. **Diff output may contain personal secrets.** It is not redacted and never grants replacement permission. Diff mode cannot combine with apply, JSON output, status, reports, saved plans, or replacement.

`--replace RELATIVE_PATH` explicitly approves replacing one conflicting regular home file after preview. Repeat for each approved path. Applying backs up original bytes privately under `~/.local/state/vixygrey-setup/backups/`; symlinks and symlink ancestors remain protected even with approval.

```sh
./setup.sh --theme-only --diff .config/ryoku/user_edits/kitty/kitty.conf
./setup.sh --theme-only --replace .config/ryoku/user_edits/kitty/kitty.conf
./setup.sh --theme-only --replace .config/ryoku/user_edits/kitty/kitty.conf --apply
```

`--theme-only` previews or deploys managed configuration without packages. `--fixed-theme` saves and selects the Dracula-Sakura palette through Ryogami in an active session; `--desktop` sets the pinned wallpaper, which must first be selected, trusted, and installed. These two options are mutually exclusive, require explicit `--apply` to change the machine, and cannot be used with `--apps-only`.

```sh
./setup.sh --theme-only
./setup.sh --theme-only --apply
./setup.sh --theme-only --fixed-theme
./setup.sh --theme-only --fixed-theme --apply
./setup.sh --apps-only --only dracula-sakura-wallpaper --trust dracula-sakura-wallpaper --apply
./setup.sh --theme-only --desktop --apply
```

Managed `.zshrc` is preserved if it already differs. To integrate with an existing Zsh setup, review the fragment and source `~/.config/vixygrey/setup.zsh` yourself, or explicitly review and approve replacement. The setup does not change your login shell.

## Exit status

| Code  | Meaning                                                                        |
| ----- | ------------------------------------------------------------------------------ |
| `0`   | Completed without blockers or preserved conflicts                              |
| `2`   | Invalid input, blocked preflight, unsupported apply host, or operation failure |
| `3`   | Existing configuration or launcher conflicts were preserved                    |
| `130` | Interrupted; completed changes remain                                          |

An apply can complete some package installations before a later failure. Resolve the error and rerun the same reviewed selection to reconcile state; it is not a cross-manager transaction.
