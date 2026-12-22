---
status: built
decisions: [desktop, flake-lock, palette]
areas: []
---

# Desktop

The [desktop](../decisions/desktop.md) decision.

## On CachyOS

Ryoku owns the desktop and `~/.config/ryoku`.
`./install` places Hallow's files in your home, lists them in `~/.local/state/hallow/manifest`, and removes one Hallow stops shipping, as it does for the system files.
How each kind of file goes in, as Ryoku 2.0.4's source and `ryoku owner` describe it:

- **Files Ryoku doesn't ship** are copied in place: bat's config and Estate theme, btop's Estate theme, Helix's config and theme, vivid's theme, yazi's `theme.toml`, the Starship layout `starship/layouts/estate.toml`, `~/Desktop/helix-guide.md`, and, with the other circle, Lazydocker's and Trippy's configs.
  bat's cache is rebuilt when its theme changes.
- **Files Ryoku lays on every update** get Hallow's fork in `~/.config/ryoku/user_edits/`, laid by `ryoku materialize`: `btop/btop.conf`, `yazi/yazi.toml`, and `pip/pip.conf`, which leaves out Ryoku's `break-system-packages`, so pip refuses to write beside pacman's Python packages.
- **Kitty:** Hallow's settings and colours go in `kitty/user.conf`, which Ryoku's `kitty.conf` includes last.
- **`LS_COLORS`**, from vivid's Estate theme, goes in `~/.config/environment.d/hallow.conf`, and reaches programs from your next login.
- **The Estate colours** become a Ryoku colour theme in `~/.local/share/ryoku/themes/estate/`, generated from `theme/palette.json` and selected with `ryoku-shell theme estate`; Ryoku's palette engine paints them into everything it themes.
- **The Estate rice**, in `~/.config/ryoku/rices/estate/`, carries fixed colours, the fonts, the window look, the touchpad settings and Hallow's Fastfetch readout, and `./install` applies it with `ryoku-hub rice apply estate input env apps`.
  Its env and apps layers replace those lists whole, so `./install` writes them as your current Hub entries with only `EDITOR` and `VISUAL` (`hx`) and the editor app (`kitty -e hx`) added or changed.
  Ryoku ignores a failed copy of the Fastfetch config, so `./install` checks it.
- **Seeds** Ryoku hands to you once, `fastfetch/config.jsonc` and `starship.toml`, Hallow never writes: the rice fills in the first, and `ryoku-hub starship set estate` the second, both with fixed palettes.
- **Yazi** is off in the palette engine's per-app list (`ryoku-hub matugen set`, which merges), so Hallow's yazi theme stays.
- **Vault:** `ryoku vault unwire`, once; Ryoku records the opt-out, and neither `ryoku update` nor `ryoku doctor` wires it again.
- **Keyring:** `ryoku keyring set unlock-on-login`, which needs SDDM autologin off; `./install` stops if it's on.

- **Install cooldowns** (developer circle): pnpm's and uv's settings are placed as on NixOS, and npm's two variables, `PNPM_HOME`, `UV_TOOL_BIN_DIR` and pnpm's folder on PATH go in `~/.config/environment.d/hallow-developer.conf`; Ryoku already sets `GOBIN`, `CARGO_INSTALL_ROOT` and `~/.local/bin` on PATH.

### What it costs

- The keyring and the look talk to Ryoku's running desktop, so outside a Ryoku session `./install` leaves them for a run from the desktop, and says so.
- The look is applied again only when its inputs change (`~/.local/state/hallow/look` keeps what it was last applied from), so Hub changes stay until then, and that run replaces those the rice carries.
- Neither `ryoku update` nor `ryoku doctor` re-applies or resets the rice, the theme, the Starship layout, the Fastfetch config or the per-app list; selecting the `estate` theme keeps doctor's one-time wallpaper migration away.
- Hallow depends on `user_edits`, `ryoku materialize`, the rice format and `ryoku-hub rice apply`, `ryoku-hub matugen set`, the Starship and Fastfetch commands, `ryoku-shell theme`, `ryoku vault unwire` and `ryoku keyring set`.
- That `environment.d` reaches the programs Hyprland starts is read from systemd's docs, not yet checked on `dev-laptop`.
- The Fastfetch readout shows the system's own small logo, so NixOS's on NixOS and CachyOS's on CachyOS.

## On NixOS, until the cut-over

- **The desktop is Noctalia on Hyprland, on every host.** Ryoku leaves `flake.nix`, `flake.lock` and every module.
- **Packages come from nixpkgs:** Noctalia, Noctalia Greeter and Hyprland, moved by lock updates like every other package.
  An upstream flake replaces a nixpkgs package only through its own issue, when a fix can't wait.
- **Home Manager writes every desktop file directly:** the Hyprland config through `wayland.windowManager.hyprland`, and Noctalia's settings through `programs.noctalia`, with `checkConfig` left on.
  Nothing else owns a file Hallow writes, so the `user_edits` copy step, the Estate rice, the Starship layout and `estate-look` go.
- **Every colour comes from `theme/palette.json`** ([palette](../decisions/palette.md)).
  Nix generates the Estate palette for Noctalia and the greeter from it, through `estate/palette.nix`, and Noctalia selects it as its custom palette.
  Hyprland's borders and GTK's named colours come from the same file; kitty, yazi, btop, Starship, Fastfetch and the rest keep their hand-drawn sigils, which `./scripts/check-palette` holds to it.
  Qt apps follow the GTK theme.
- **Noctalia's runtime templates stay off** (`enable_builtin_templates = false`), so nothing but Home Manager writes app colours.
- **Login goes through greetd and Noctalia Greeter**, in place of Ryoku's SDDM theme; Noctalia's lock screen replaces qylock.
- **Machines still don't update their own inputs** ([flake-lock](../decisions/flake-lock.md)). With Ryoku gone, no input is pinned to a commit, and `nix flake update` again moves every input; the weekly lock update (#311) needs no special case.

### What it costs

- Hallow owns its whole desktop: keybindings, window rules, animations, the bar's layout and the lock screen are Hallow's to write and keep, where Ryoku provided them before.
- A change to a desktop file reaches the machine at the next switch, with no login-time service and no second owner to undo it.
- The Estate look no longer depends on Ryoku commands, and the folders Ryoku owned (`~/.config/ryoku`) are no longer touched.
- Noctalia's settings panel still works, and its changes stay until the next switch replaces the settings file.
- **Upgrades:** a renamed or removed Noctalia setting fails the build, not the desktop, as long as `checkConfig` does what its docs say; that is checked on `dev-laptop` before this lands.
- nixpkgs trails Noctalia's releases (5.6.0 against 5.8.0 on 2026-12-18), so its fixes arrive later than upstream's.
- One compositor everywhere means one config, and `dev-laptop` tests what `gaming` runs.
- Wallpaper-driven colours go: Noctalia could derive a palette from the wallpaper, but Hallow's palette is always Estate.
- Zen no longer follows Estate: Ryoku's palette bridge extension went with Ryoku, so Zen shows its own theme until Hallow gives it one (#334).
- Ryoku's extra packages go with it, unless Hallow installs them itself: Nautilus, mpv, Docker, QEMU and the shell tools stay; system-wide Node, Python, uv and gcc, `gh`, fish, neovim and Ryoku's extra fonts and cursor themes don't.
- **Existing machines** keep Ryoku's leftovers after the switch: `~/.config/ryoku`, the files Ryoku materialized into `~/.config`, and Ryoku's state.
