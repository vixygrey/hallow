---
status: built
decisions: [desktop, palette]
specs: []
---

# Desktop

The [desktop](../decisions/desktop.md) decision.

## On CachyOS's Hyprland and Noctalia edition

The machine is installed from the CachyOS ISO with Hyprland at the desktop step and Limine as the bootloader.
That installs `cachyos-hypr-noctalia`, which brings Hyprland under uwsm, Noctalia, Noctalia Greeter on greetd, kitty and Dolphin, and lays the edition's config in `/etc/skel`, which a new user gets once.
`./install` refuses a machine without `cachyos-hypr-noctalia`.
It places Hallow's files in your home, lists them in `~/.local/state/hallow/manifest`, and removes one Hallow stops shipping, as it does for the system files.
Read from `cachyos-hypr-noctalia` 1.2.6's source, Noctalia 5.8's, Umbriel 1.1's and uwsm's docs, and a fresh install on `dev-laptop` (#375):

- **Managed lines.** In a file the edition owns, Hallow keeps only lines it marks with `# hallow: ./install manages the next line` (`--` in Lua) on the line before, the way `lib/kernel.sh` keeps its line in `/etc/default/limine`.
  `./install` puts each back once when it's missing, changed or doubled, and leaves every other line as it is:

  | File                          | Hallow's line                                                                                    | Why                                                      |
  | :---------------------------- | :----------------------------------------------------------------------------------------------- | :------------------------------------------------------- |
  | `~/.config/hypr/hyprland.lua` | `require("hallow")`, at the end                                                                  | loads `~/.config/hypr/hallow.lua` after CachyOS's config |
  | `~/.config/kitty/kitty.conf`  | `include hallow.conf`, at the end                                                                | loads `~/.config/kitty/hallow.conf`                      |
  | `~/.zshrc`                    | `source ~/.config/zsh/hallow.zsh`, at the end                                                    | loads Hallow's zsh file after `cachyos-zsh-config`       |
  | `/etc/pacman.conf`            | `NoExtract = usr/share/wayland-sessions/hyprland.desktop`, first in `[options]`                  | keeps the plain Hyprland session out                     |
  | `/etc/pam.d/greetd`           | `pam_gnome_keyring.so`, after the last `auth` line and at the end as `session` with `auto_start` | your login password unlocks the Login keyring            |

- **`/etc/skel`.** A package update changes only `/etc/skel`, never your home.
  `./install` records each file's hash there in `~/.local/state/hallow/skel`, and when one has changed or arrived since, names it with the `diff` command that shows what to merge; it never merges for you.
- **`.pacnew`.** `/etc/pacman.conf`, `/etc/pam.d/greetd` and `greeter.toml` are files pacman keeps through updates, so a changed default arrives beside one as `.pacnew`, and `./install` names it.
- **Hyprland.** `hallow.lua` sets borders, gaps, rounding and the touchpad (no tap to click, clickfinger, no natural scrolling), and rebinds three of CachyOS's keys: `SUPER + W` opens Zen, `SUPER + E` Luciole and `SUPER + T` Helix in kitty.
  `hyprctl reload` prints `ok` even when `require("hallow")` fails, so `hyprctl configerrors` is the check.
- **The laptop's panel.** Umbriel uses scale 1.0 unless an output section sets one, and Hyprland picked 2 by itself, so both sessions set `dev-laptop`'s panel to 1.875, which divides its 2880x1920 evenly, into 1536x1024 (#401).
  Umbriel matches the panel by the identity `umbriel outputs` prints as its `Config name`, and Hyprland by the start of its description, with a `desc:` rule that wins over CachyOS's rule for every monitor, so one file serves every host and no other monitor matches.
  The panel reports no serial, so the same panel model on another machine gets 1.875 too, and each monitor that needs a scale is one more hardware-specific section in Hallow's files.
- **Umbriel.** CachyOS ships no Umbriel config, and Umbriel reads only the first `config.toml` it finds, so Hallow owns `~/.config/umbriel/config.toml`.
  It includes `/usr/share/umbriel/config.toml`, keybindings and all, then sets Hallow's changes, which win because the including file is applied last: `autostart = ["noctalia"]`, since the packaged config starts nothing, and the same borders, gap, rounding and touchpad as Hyprland.
  Its `[keybinds]` merge into the packaged ones by key, and put Noctalia's panels on the keys CachyOS's Hyprland config gives them: `Mod + Space` the launcher, `Mod + Z` Noctalia's settings, `Mod + X` its control center and `Mod + A` its notifications (#401).
  `Mod + Space` was the packaged key for the scratchpad, Umbriel's place for windows set aside, so the scratchpad moves to Hyprland's keys for its special workspace: `Mod + S` shows or hides it and `Mod + Shift + S` moves a window there; its other packaged keys stay.
  The packaged bind on `Mod` pressed alone opens the launcher too, when held a little longer than a quick tap; why a quick tap doesn't fire it isn't known.
  It lists `noctalia.toml` last in `[include.optional]`, where Noctalia's `umbriel` template keeps it, so the template leaves the file alone.
  CI's System files job validates it against Arch's `umbriel` package with `umbriel config validate`.
- **Noctalia.** Noctalia reads every `*.toml` in `~/.config/noctalia/` in name order, so `hallow.toml` comes after CachyOS's `config.toml` without editing it.
  It sets the shell font to Linux Libertine, the custom palette `Estate`, and the whole list of Noctalia's templates, since a list replaces CachyOS's rather than adding to it.
  A change in Noctalia's Settings goes to `~/.local/state/noctalia/settings.toml`, which wins over both until you undo it there; Hallow doesn't write that file.
- **The Estate look.** `theme/noctalia.json` is `gildframe paint noctalia`'s output, held to `theme/palette.json` by `./scripts/check-gildframe`, and `./install` copies it to `~/.config/noctalia/palettes/Estate.json`.

  | App                                                           | Painted by                                                                             |
  | :------------------------------------------------------------ | :------------------------------------------------------------------------------------- |
  | Noctalia, kitty's colours, GTK 3 and 4, Qt, Alacritty         | Noctalia's templates, on in CachyOS's config                                           |
  | Hyprland's borders, Umbriel, Luciole                          | Noctalia's `hyprland`, `umbriel` and `luciole` templates, which `hallow.toml` turns on |
  | The greeter                                                   | `scheme = "Synced"`, which follows Noctalia's palette                                  |
  | Zen's window and its own pages                                | Hallow's two Noctalia templates, imported in each Zen profile ([below](#zen))          |
  | Helix, btop, bat, yazi, Starship, Fastfetch, `LS_COLORS`, OMP | Hallow's sigils; Noctalia's `btop` template is off                                     |

- **kitty.** `hallow.conf` sets JetBrains Mono, `background_opacity 0.55` (CachyOS's is `0.6`), the padding and Hallow's settings; Noctalia's template paints its colours.
- **zsh.** `./install` makes zsh your login shell in place of the fish CachyOS's installer chooses, keeping `cachyos-zsh-config`.
  `cachyos-zsh-config` brings oh-my-zsh with fzf's key bindings, autosuggestions, syntax highlighting and history substring search.
  Hallow's zsh file turns off `correct_all`, which oh-my-zsh's `ENABLE_CORRECTION` sets, and replaces Powerlevel10k's prompt with Hallow's Starship layout.
  It runs Powerlevel10k's teardown, `prompt_powerlevel9k_teardown`, which removes the hooks that would start its configuration wizard at the first prompt, before Starship's; CI's System files job loads the file after Powerlevel10k and checks none of its hooks are left.
  `cachyos-zsh-config` first starts Powerlevel10k's instant prompt from its cache in `~/.cache`, which holds the shell's output in a file until one of those hooks hands the terminal back, so before the teardown Hallow's file runs `p10k clear-instant-prompt` and removes the cache and the dump it reads, which nothing refreshes once Powerlevel10k is gone (#409).
  CI's System files job runs zsh in a terminal, with a cache Powerlevel10k wrote, and checks a command's output arrives and the cache is gone.
  The cost: a new shell no longer draws a prompt before zsh has finished loading.
  It adds zoxide as `cd`, mise, fzf's pickers through fd, and Atuin on Ctrl-R, with suggestions from completion, then this shell's history, skipping commands of 50 characters or more; each starts only when its command is installed.
  Its aliases (`cat` for bat, `ls`, `ll`, `la` and `lt` for eza, `top`, `dl`, `y`, `dig` and `df`) and Fastfetch are only for you: a coding agent sets `AI_AGENT` and gets plain commands and no readout, which CI's System files job checks.
  It sources `~/.zshrc.local` last, your own file, which Hallow never writes.
- **tealdeer** downloads its tldr pages on first use and again when they're a month old, from Hallow's `~/.config/tealdeer/config.toml`, with the terminal circle.
- **Copied in place**, because nothing else writes them: bat's config and Estate theme, btop's config and theme, Fastfetch's config, Helix's config and theme, `starship.toml`, vivid's theme, yazi's `theme.toml` and `yazi.toml`, `~/Desktop/helix-guide.md`, and, with the other circle, Lazydocker's and Trippy's configs and `hallow-agents.conf`, which turns off Copilot CLI's self-updates.
- **Written once**, with the other circle, where nothing is, and then yours, because the app writes them too: OMP's `config.yml`, herdr's `config.toml`, which starts from the Estate palette with its update checks off, and an empty `~/.npmrc`, which Copilot CLI's sandbox needs to exist ([design/sandbox.md](sandbox.md#coding-agents-with-their-own-sandboxes)).
  bat's cache is rebuilt when its theme changes.
- **The login screen.** `./install` sets `[session] default` in `/var/lib/noctalia-greeter/greeter.toml` to the host's `HALLOW_SESSION` (`Umbriel` or `Hyprland (uwsm-managed)`), and `[auth] allow_empty_password` to `false` unless greetd's own auth stack runs `pam_fprintd.so`, since an empty-password login can't unlock the keyring (#403).
  The greeter submits an empty password only to start fingerprint or smartcard login in PAM, so fingerprint login for another service, such as the sudo line CachyOS's `chwd` adds, doesn't count.
  `./install` reads `/etc/pam.d/greetd`'s `auth` and `-auth` lines, skipping comments, follows `include` and `substack` controls and `@include` lines to the files they name, reading each once, reads a bracketed control such as `[success=1 default=ignore]` whole, and matches the module by its file name; a file the stack names that doesn't exist stops it, since PAM would fail on it too.
  It reads only that much of PAM's syntax, and doesn't detect smartcard login.
  To use fingerprint login at the login screen, add `pam_fprintd.so` to greetd's stack or a file it includes, and run `./install` again.
  It changes only those keys, and refuses while greetd's config has an `[initial_session]`, which signs you in with no password.
  The plain `Hyprland` session starts Hyprland without the user manager's environment, so `./install` removes its file and the managed `NoExtract` line keeps it out.
  The `Hyprland (uwsm-managed)` session runs `uwsm start -e -D Hyprland hyprland.desktop`, which looks that entry up by name, so `system/base/` places a copy at `/usr/local/share/wayland-sessions/hyprland.desktop` with `NoDisplay=true`: the greeter skips it, and uwsm, which refuses only a `Hidden` entry, runs it.
  The greeter drops a second session with the same `Name`, not the same file name, so the packaged copy has to stay out for the hidden one to stay hidden.
  CI's System files job checks the copy is the `hyprland` package's entry with only `NoDisplay=true` added; a Hyprland update that changes the packaged entry fails that check until Hallow's copy follows it.
- **Keyring.** The edition asks for a Secret Service and brings none, so the base list installs `gnome-keyring`, unlocked by the managed PAM lines.
- **Default apps.** Zen is the browser (`xdg-settings`, `BROWSER`) and Luciole the file manager for `inode/directory` (`xdg-mime`); Dolphin stays, since `cachyos-hypr-noctalia` depends on it.
- **Session variables** go in `~/.config/environment.d/`: `LS_COLORS` from vivid's Estate theme in `hallow.conf`, `EDITOR`, `VISUAL` and `BROWSER` in `hallow-session.conf`, and, with the developer circle, npm's two variables, `PNPM_HOME`, `UV_TOOL_BIN_DIR`, `GOBIN`, `CARGO_INSTALL_ROOT` and `~/.local/bin` and pnpm's folder on PATH in `hallow-developer.conf`.
  Both sessions start from the user manager's environment: uwsm runs Hyprland as a systemd user unit, and `start-umbriel` starts `umbriel.service`.
  uwsm then reads `~/.config/uwsm/env`, where CachyOS sets `BROWSER` to Firefox, and `~/.config/uwsm/env.d/hallow` after it sets Zen again.

### Zen

- Noctalia renders Hallow's templates, `~/.config/noctalia/templates/zen-userChrome.css` and `zen-userContent.css`, into `~/.local/state/hallow/zen/`, through the two user templates in `hallow.toml`.
  They name only colour tokens `theme/noctalia.json` defines, which `./scripts/check-palette` holds them to, and Estate has no light palette, so they apply in both modes.
- `./install` reads Zen's `profiles.ini` in `~/.config/zen`, where Zen keeps profiles since Firefox 147, and `~/.zen`, and for each listed profile whose folder exists puts a managed line first in `chrome/userChrome.css` and `chrome/userContent.css`, an `@import` of the rendered file, and one last in `user.js`, which turns on `toolkit.legacyUserProfileCustomizations.stylesheets`.
  The rest of each file stays yours.
- With no profile yet, `./install` creates none: it says to start Zen once, then run it again.

### What it costs

- CachyOS's later defaults reach your home only when you merge them; `./install` names each changed `/etc/skel` file and `.pacnew`, and leaves the merge to you.
- Hallow depends on the edition's file layout: `hyprland.lua`'s `require` lines, `kitty.conf`, `~/.zshrc` sourcing `cachyos-zsh-config`, `greeter.toml`'s keys, and Noctalia's and Umbriel's merge order.
- Umbriel is young and runs every day on the dev hosts, with its packaged keybindings, which differ from Hyprland's except for the launcher, Noctalia's panels and the scratchpad.
- A Noctalia Settings change outlasts `./install` until you undo it in `~/.local/state/noctalia/settings.toml`.
- Zen reads its stylesheets only when it starts, so a palette change shows after a restart.
- Zen's stylesheets use Zen's own CSS variables and element ids, which aren't a stable interface: a Zen update can leave parts unstyled, and a Zen mod can override them.
- A Zen profile made after `./install` gets Estate on the next `./install`.
- The Fastfetch readout shows CachyOS's own small logo.
