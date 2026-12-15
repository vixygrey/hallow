# Dressing Ryoku in Estate

What can be set declaratively in this flake, and what authoring a lock screen, bar style, Super+Esc panel or widget involves.
Everything here was read from Ryoku's source (`Ryoku-dev/Ryoku-on-NixOS`, stable lane), December 2026.

Ryoku on NixOS is in public beta and moves fast (upstream syncs every 20 minutes).
Formats below can change; re-check them against the source before building on them.

## The ground rules

- **Ryoku owns `~/.config/ryoku`.** Its NixOS module refuses Home Manager files there, except under `~/.config/ryoku/user_edits/`, which it lays over its own config. Its materializer skips symlinks there, so Hallow copies regular files in ([ADR-0006](decisions/0006-ryoku-files-by-ryokus-own-mechanisms.md)).
- **Colours are a Ryoku theme**, not Stylix. `home/estate-ryoku.nix` writes `~/.local/share/ryoku/themes/estate/scheme.json`, and matugen spreads it to every app Ryoku themes (Kitty, GTK, Qt, btop, Hyprland borders and about 20 more). Yazi is the exception: `estate-look` turns it off in matugen's per-app list, so Hallow's own yazi theme stays ([ADR-0006](decisions/0006-ryoku-files-by-ryokus-own-mechanisms.md)).
- **Everything else visual is a rice**: one document that carries the look keys of `shell.json`, `launcher.json`, `hypr.json`, `ryogami.json` and friends. Applying a rice sets only the keys it carries and leaves the rest alone. The `estate-look` user service turns Yazi off in matugen's per-app list, installs the rice and applies it, selects the Estate Starship layout, then selects the Estate theme, whenever any of them changes.

## Fonts: done, in the rice

Set under `look.shell` in `home/estate-ryoku.nix`:

| Key                     | What it sets                                                                        |
| :---------------------- | :---------------------------------------------------------------------------------- |
| `fontFamily`            | The shell's UI font (bar, launcher, Hub, panels). Ryoku's default is Space Grotesk. |
| `terminalFontFamily`    | Kitty's font, written to Kitty's `current-font.conf`.                               |
| `fontSize`, `fontScale` | Base size and overall scale.                                                        |

The Estate rice uses Linux Libertine for the shell UI and JetBrainsMono Nerd Font for Kitty and terminal text.
Both fonts are installed through `fonts.packages` in `modules/ryoku.nix`.
A rice can also bundle font files (`assets.fonts`), but on NixOS a package is cleaner.

A more ornate gothic display face works better on the lock screen than as the UI font: it bundles its own fonts and is drawn large.

## Touchpad and input: a rice layer, not look

`input` is a behavior layer, so it does not belong under `look.hypr`; Ryoku's own rice test rejects it there.
A rice carries it under the top-level `layers` map:

```json
"layers": { "input": { "naturalScroll": true, "tapToClick": true } }
```

`ryoku-hub rice apply <slug>` applies only the look sections; name the layer to apply it, `ryoku-hub rice apply estate input`, or `all` for every layer.
The input layer deep-merges over the live `hypr.json` input section, so keys the rice omits keep whatever was set in the Hub.
The Hyprland provider renders the touchpad keys (`naturalScroll`, `tapToClick`, `tapAndDrag`, `clickfinger`, `middleEmulation`, `touchScrollFactor`, `disableWhileTyping`) as the `touchpad = { ... }` block; hosts without a touchpad ignore them.
Hallow's Estate rice sets the touchpad block this way (`home/estate-ryoku.nix`) and leaves the keyboard keys to you.

## Visual tuning without code: capture it from the Hub

Most of the look is plain settings: launcher variant and radius, dock style, frame and corner radius, blur, transparency, animation curves, bar style, and which widgets sit in which bar.
You don't need to write any of it by hand.

1. Tweak it in the Hub until it looks right.
2. Capture it: `ryoku-hub rice capture my-look` (or save a rice in Settings, Appearance, Rices).
3. Copy the keys you care about from the captured `~/.config/ryoku/rices/my-look/rice.json` into `rice.look` in `home/estate-ryoku.nix`. Use a different name than `estate`, so the capture never overwrites the rice this flake manages.

The bar layout lives under `look.shell.bars` (top, left, right and bottom bars, each with lists of widget names) and `look.shell.frameBars`.
Both are declarable the same way.

## Lock screen: a qylock skin

The same QML serves both the session lock and the SDDM sign-in screen.

**Format.**
A skin is a folder:

```
estate/
  Main.qml          the scene (QtQuick, imports SddmComponents 2.0)
  theme.conf        [General] settings the scene reads as config.*
  metadata.desktop  name and description
  font/             fonts the skin bundles
  i18n/             translations
  preview.gif       optional
```

Inside `Main.qml`, `isQuickshell` and `isSessionLock` tell the scene whether it is running as the lock or as the SDDM greeter.
Fingerprint hints arrive as `sddm.fingerprint*` props.

**Starting point.**
Copy Ryoku's built-in `clockwork/orbital` skin (`ryoku/lockscreen/qylock/themes/clockwork/orbital/`) and restyle it.
Ryoku is GPL-3.0, so a skin derived from it is GPL-3.0 too if you ever share it.
For private use, that changes nothing.

**Installing it with this flake.**
Put the skin at `estate/lockscreen/estate/` (with its `Main.qml`).
On the next switch:

- Home Manager copies it into `~/.local/share/qylock/themes/estate` as real files. A Nix-store symlink won't work, because Ryoku's SDDM helper refuses a skin whose real path leaves that folder.
- The rice gains `assets.lock = "estate"`, which selects it.

Two limits:

- The Hub's lock screen picker lists only skins installed through Ryostore. Yours is selected by the rice, not the picker.
- The SDDM sign-in screen picks up a skin through Ryoku's `ryoku-sddm-theme-apply` helper, which the Hub runs. Check after the first switch whether the greeter shows Estate, and run the helper once if it doesn't.

**Test safely.**
A broken lock skin can lock you out.
Keep a second TTY logged in (Ctrl+Alt+F3) while you test, and have `rm -r ~/.local/share/qylock/themes/estate` ready.

## Bar styles

**Format.**
A folder with a `Scene.qml` (the whole bar) and a `manifest.json`:

```json
{
  "id": "estate",
  "name": "Estate",
  "summary": "...",
  "description": "...",
  "scene": "Scene.qml",
  "tags": ["rail"]
}
```

The built-in styles are in `shell/quickshell/shell/modules/bar/barstyles/` (`sumi`, `karuma`, `orpheus`, `chroma`, `iris`, `kairos`, `qsbar`, `python`, `nomarchy`), registered in `services/BarProducts.qml`.
They are the best references.

**Installing is the hard part.**
Store-installed bar styles need a Ryostore receipt and a content-addressed view.
Today, only plugins can be installed from a local folder.
So:

1. **Develop** against a Ryoku checkout with `shell/dev-run.sh`, which runs the shell from source.
2. **Ship** it one of three ways:
   - Contribute it to Ryoku's extras registry (Ryostore). Everyone gets it, receipts included.
   - Ask Ryoku to extend `ryostore install --from <dir>` to bar styles. The plugin path already exists (`provider_plugins_local.go`), so it's a natural request.
   - Patch it into Ryoku's shell package with a Nix overlay (add the folder and a `BarProducts.qml` entry). That's fully private and declarative, but it breaks whenever upstream changes `BarProducts.qml`, which, at a 20-minute sync cadence, will happen.

## The Super+Esc panel (and launchers, docks, OSDs, notifications)

These are "shell QML products": folders of QML the shell runs, each with one entry file:

| Product                      | Entry file                   | Picked in              |
| :--------------------------- | :--------------------------- | :--------------------- |
| Super+Esc panel ("sidebars") | `Sidebar.qml`                | Settings, Overlays     |
| App launcher (Super+Space)   | `Main.qml` (+ `Preview.qml`) | Settings, App Launcher |
| Dock                         | `Dock.qml`                   | Edit desktop, Dock     |
| On-screen displays           | `Osd.qml`                    | Settings, Overlays     |
| Notification cards           | `Card.qml`                   | Settings, Overlays     |

They install like bar styles, through Ryostore receipts, so the same three shipping routes apply.
Each ships one built-in "ryoku" design to read first, in `shell/quickshell/shell/`.
Colours follow the Estate theme automatically, so an Estate design is about shape and type, not colour.

## Widgets

Two kinds:

- **The built-in widgets** (clock, tray, workspaces, network, audio, battery, quick settings and so on) are placed with the rice's bar layout. That's declarative already.
- **New widgets are plugins**, using the plugin ABI of the **Nomarchy** bar style (ported from Omarchy). A plugin is a folder with a `manifest.json`:

  ```json
  {
    "schemaVersion": 1,
    "id": "estate.vigil",
    "name": "Vigil",
    "version": "1.0.0",
    "kinds": ["bar-widget"],
    "entryPoints": { "barWidget": "BarWidget.qml" }
  }
  ```

  The kinds are `bar-widget`, `panel`, `overlay`, `menu`, `service` and `bar`.
  Examples are in `barstyles/nomarchy/plugins/`.
  Plugins are the one product that installs from a local folder: `ryostore install plugins <id> --from <dir>` (or `ryoku plugin add`).
  That makes them declarable in this flake with the same stamp-and-apply service as the rice.
  The catch: plugins run inside the Nomarchy bar style only.
