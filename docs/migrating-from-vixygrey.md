# Moving from vixygrey

Hallow was once called `vixygrey-linux-setup`. With the new name it keeps its files in new places:

| Old location                     | Hallow's location        | What lives there                                    |
| -------------------------------- | ------------------------ | --------------------------------------------------- |
| `~/.config/vixygrey/`            | `~/.config/hallow/`      | Zsh fragment, private Starship and Fastfetch sigils |
| `~/.local/state/vixygrey-setup/` | `~/.local/state/hallow/` | Receipts, replacement backups, the setup lock       |
| `~/.local/share/vixygrey/`       | `~/.local/share/hallow/` | Archive apps, helper venvs, npm and pnpm prefixes   |

A machine that has never been touched by the old setup needs none of this. Begin with the [README](../README.md).

On a machine the old setup already touched, Hallow does not recognize the old folders. Each archive app's launcher in `~/.local/bin/` points into `~/.local/share/vixygrey/` by absolute path, and Hallow's receipts only describe its own folders. So **do not move or rename the old folders by hand**. Old receipts moved into `~/.local/state/hallow/` are rejected as invalid, and old launchers left in place surface as preserved conflicts. Instead, retire the old rite and let Hallow cast a fresh one, as described below.

Hallow will not do any of this for you. Every step is a deliberate, reviewable choice, just as it should be.

## 1. Scry first

From the Hallow checkout, preview the same circles you used before:

```sh
./setup.sh --circle base,terminal,developer
```

Expect archive apps, npm and pnpm tools, and the Vulkan check to show as planned again. Their old installs live in the old folders and are invisible to Hallow. Launchers that still point at the old folders show up as conflicts.

## 2. Retire the old launchers

List the launchers in `~/.local/bin/` that the old setup wrote. They are small scripts that `exec` into `~/.local/share/vixygrey/`:

```sh
grep -lIs '/.local/share/vixygrey/' ~/.local/bin/*
```

Read the list. Every match is a launcher the old setup made for an archive app or a Python helper. Move them out of the way rather than deleting them:

```sh
mkdir -p ~/vixygrey-retired/bin
grep -lIs '/.local/share/vixygrey/' ~/.local/bin/* | xargs -r -I{} mv -- {} ~/vixygrey-retired/bin/
```

`~/.local/bin/hx` doesn't point into the old folders, and Hallow writes an identical copy, so leave it alone.

## 3. Set the old state aside

Keep the old replacement backups: they hold the original bytes of any file you ever let the old setup replace. Move the whole state folder aside so nothing reads it by accident:

```sh
mv ~/.local/state/vixygrey-setup ~/vixygrey-retired/state
```

Your original files are in `~/vixygrey-retired/state/backups/` if you ever need them.

## 4. Re-point the shell

The old `.zshrc` sources `~/.config/vixygrey/setup.zsh`. Hallow's `.zshrc` sources `~/.config/hallow/setup.zsh` instead, and because the two differ, Hallow preserves yours as an old ward. Choose one of these:

- **If you never changed the managed `.zshrc`**, scry it and then let Hallow replace it. The old file is backed up first.

  ```sh
  ./setup.sh --theme-only --scry .zshrc
  ./setup.sh --theme-only --replace .zshrc --bind
  ```

- **If your `.zshrc` is your own**, edit its source line by hand to point at `~/.config/hallow/setup.zsh`.

Until a new shell starts, your PATH still includes the old npm and pnpm folders. Open a fresh terminal after binding.

## 5. Bind

Bind the same circles you scried in step 1:

```sh
./setup.sh --circle base,terminal,developer --bind
```

Hallow reinstalls archive apps, helper venvs, and npm/pnpm tools under `~/.local/share/hallow/`, writes fresh launchers and receipts, and draws its sigils into `~/.config/hallow/`. Packages from pacman, the AUR, Flatpak, and uv tools were never in the old folders, so they show as already installed.

Fonts live in `~/.local/share/fonts/`, not in the old folders. If a font file shows as a preserved conflict, it is the same font that the old setup's receipt used to track. Scry it, then either `--replace` it or leave it be.

## 6. Clear the old ground

Once a fresh terminal runs cleanly and `./setup.sh --vigil` reports what you expect, remove the old folders:

```sh
rm -rf ~/.config/vixygrey ~/.local/share/vixygrey
```

Keep `~/vixygrey-retired/` for as long as you like. It holds only the retired launchers and the old backups and receipts, and Hallow never reads it.
