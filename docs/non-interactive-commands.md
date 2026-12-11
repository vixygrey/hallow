# The non-interactive rite

Run `./setup.sh` with an explicit non-interactive flag, or with no arguments when stdin or stdout is not a terminal. Without `--bind` (`--apply`) or `--bind-plan` (`--apply-plan`), Hallow only scries: planning is read-only. **Never run Hallow itself with `sudo`**. Binding requires a non-root user on Ryoku (CachyOS edition) x86_64; the rite may invoke `sudo pacman` for selected packages. Complete [the consecration](machine-commissioning.md) before the first binding.

For the guided rite, see the [README](../README.md). `./setup.sh --help` gives the current option syntax.

Every themed flag is an exact synonym for its plain flag. Use whichever you like, and mix them freely; the examples below use both.

## Choosing and scrying

Without a selection flag, non-interactive planning selects the whole grimoire and every sigil; it does **not** fall back to the guided rite's `base` circle. Read the scrying and narrow the selection before you bind.

| Themed                 | Plain                   | Effect                                                                                                     |
| ---------------------- | ----------------------- | ---------------------------------------------------------------------------------------------------------- |
| `--circle NAME[,NAME]` | `--profile NAME[,NAME]` | Choose checked-in circles: `base`, `terminal`, `developer`, `cloud`, `security`, `desktop`, `ai`, `other`. |
| `--summon ID[,ID]`     | `--only ID[,ID]`        | Summon catalog IDs or aliases, alone or alongside a circle.                                                |
| `--banish ID[,ID]`     | `--skip ID[,ID]`        | Banish entries from the selection; banishment wins over summoning.                                         |
|                        | `--apps-only`           | Plan applications without sigils (managed configuration files).                                            |
|                        | `--theme-only`          | Plan sigils without applications; cannot be combined with application selection flags.                     |
| `--invite ID[,ID]`     | `--trust ID[,ID]`       | Invite named strangers (third-party sources) in for this run. Choosing never invites on its own.           |
|                        | `--format json`         | Print machine-readable output instead of text.                                                             |
|                        | `--quiet`               | Omit already-satisfied `INSTALLED`/`UNCHANGED` lines from text scrying.                                    |
| `--bind`               | `--apply`               | Bind the reviewed selection; without it, Hallow only scries.                                               |

Selection and invitation flags accept comma-separated values and can be repeated. A required stranger left uninvited blocks the plan; there is no invite-all or ignore-errors option. A blocker stops the rite before anything is bound. Old wards (existing different home files) are preserved, never overwritten.

```sh
./setup.sh --apps-only --circle base
./setup.sh --apps-only --circle base,terminal --banish btop
./setup.sh --apps-only --summon omp,posting --invite omp,posting
# Only after reading that scrying:
./setup.sh --apps-only --summon omp,posting --invite omp,posting --bind
```

`--grimoire` (`--list`) opens the grimoire: catalog IDs, methods, sources, notes, and circle memberships. It accepts selection flags and `--format json`:

```sh
./setup.sh --grimoire --circle base
./setup.sh --grimoire --summon omp,posting --format json
```

`--validate-catalog` checks that the grimoire is sound, without planning. `--completion bash` and `--completion zsh` print shell completion scripts for every flag (themed and plain), ID, and circle without installing them. `--help` shows the built-in option reference.

## Vigil and divination

`--vigil` (`--status`) keeps watch: it reports the state of selected applications and sigils without writing to your home. Add `--format json` for structured output. `--divine` (`--doctor`) reads the machine's readiness: OS, architecture, package managers, Ryogami, Vulkan, and disk space. Neither installs or repairs anything, and neither combines with binding, replacement, or desktop activation.

```sh
./setup.sh --vigil --apps-only --summon omp --invite omp --format json
./setup.sh --divine --format json
```

## Inscribed plans

`--inscribe FILE` (`--plan-out FILE`) writes a new JSON plan to a path you choose explicitly; pair it with `--format json`. `--bind-plan FILE` (`--apply-plan FILE`) binds a reviewed plan without repeating selection or invitation flags. Hallow checks the schema, the grimoire digest, and the selection intent, then plans again under the setup lock. It never executes saved actions verbatim. Editing the grimoire or the circles invalidates inscribed plans, so inscribe them again. Filesystem and package state is rechecked at binding.

```sh
./setup.sh --apps-only --circle base --format json --inscribe base-plan.json
./setup.sh --bind-plan base-plan.json
```

Inscribed plans can include local conflict details, so read them before sharing. `--bind-plan` is itself a binding and accepts no extra selection or invitation flags.

## Sigils, old wards, and vestments

`--scry RELATIVE_PATH` (`--diff`) compares one exactly selected sigil with the file already in your home, changing nothing. Repeat the flag for more paths. Only printable UTF-8 sigils within size limits are eligible; symlinks and binary data are refused. **Scrying output may contain personal secrets.** It is not redacted, and it never grants permission to replace anything. Scrying a file cannot be combined with binding, JSON output, vigil, reports, inscribed plans, or replacement.

`--replace RELATIVE_PATH` breaks one old ward: after scrying, it approves replacing that one conflicting regular home file. Repeat it for each approved path. Binding first backs up the original bytes privately under `~/.local/state/hallow/backups/`. Symlinks and symlinked parent folders stay protected even with approval.

```sh
./setup.sh --theme-only --scry .config/ryoku/user_edits/kitty/kitty.conf
./setup.sh --theme-only --replace .config/ryoku/user_edits/kitty/kitty.conf
./setup.sh --theme-only --replace .config/ryoku/user_edits/kitty/kitty.conf --bind
```

`--theme-only` scries or draws the sigils without packages. The vestments are separate. `--fixed-theme` saves and selects the Dracula-Sakura palette through Ryogami in an active session. `--desktop` sets the pinned wallpaper, which must first be summoned, invited, and installed. The two are mutually exclusive, change nothing without an explicit `--bind`, and cannot be used with `--apps-only`.

```sh
./setup.sh --theme-only
./setup.sh --theme-only --bind
./setup.sh --theme-only --fixed-theme
./setup.sh --theme-only --fixed-theme --bind
./setup.sh --apps-only --summon dracula-sakura-wallpaper --invite dracula-sakura-wallpaper --bind
./setup.sh --theme-only --desktop --bind
```

If your `.zshrc` already differs from Hallow's, it is preserved. To fold Hallow into an existing Zsh setup, read the fragment and source `~/.config/hallow/setup.zsh` yourself, or scry and explicitly approve the replacement. Hallow does not change your login shell.

## Exit status

| Code  | Meaning                                                                      |
| ----- | ---------------------------------------------------------------------------- |
| `0`   | The rite completed with no blockers and no preserved conflicts               |
| `2`   | Invalid input, blocked preflight, unsupported host for binding, or a failure |
| `3`   | Old wards stood: existing configuration or launcher conflicts were preserved |
| `130` | Interrupted; what was bound stays bound                                      |

A binding can finish some package installations before a later step fails. Resolve the error and run the same reviewed selection again to reconcile; the rite is not a transaction across package managers.
