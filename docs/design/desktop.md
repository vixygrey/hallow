---
status: built
decisions: [desktop, palette]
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

- **Install cooldowns** (developer circle): pnpm's and uv's settings are placed as they are, and npm's two variables, `PNPM_HOME`, `UV_TOOL_BIN_DIR` and pnpm's folder on PATH go in `~/.config/environment.d/hallow-developer.conf`; Ryoku already sets `GOBIN`, `CARGO_INSTALL_ROOT` and `~/.local/bin` on PATH.

### What it costs

- The keyring and the look talk to Ryoku's running desktop, so outside a Ryoku session `./install` leaves them for a run from the desktop, and says so.
- The look is applied again only when its inputs change (`~/.local/state/hallow/look` keeps what it was last applied from), so Hub changes stay until then, and that run replaces those the rice carries.
- Neither `ryoku update` nor `ryoku doctor` re-applies or resets the rice, the theme, the Starship layout, the Fastfetch config or the per-app list; selecting the `estate` theme keeps doctor's one-time wallpaper migration away.
- Hallow depends on `user_edits`, `ryoku materialize`, the rice format and `ryoku-hub rice apply`, `ryoku-hub matugen set`, the Starship and Fastfetch commands, `ryoku-shell theme`, `ryoku vault unwire` and `ryoku keyring set`.
- That `environment.d` reaches the programs Hyprland starts is read from systemd's docs, not yet checked on `dev-laptop`.
- The Fastfetch readout shows CachyOS's own small logo.
