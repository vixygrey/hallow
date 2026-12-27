# Helix, at a glance

Helix is your default editor (`hx`).
Hallow places this guide on your Desktop as `helix-guide.md`; it lives in the repository at `docs/helix-guide.md`.

The first thing to learn: **in Helix you select first, then act.**
`w` doesn't only move to the next word, it selects it.
`d` then deletes whatever is selected.
Every command shows its reach before it touches anything.

Run `hx --tutor` once.
It takes about half an hour and covers everything below by hand.

## Modes

| Key                     | Does                                                      |
| ----------------------- | --------------------------------------------------------- |
| `Esc`                   | Back to normal mode                                       |
| `i` / `a`               | Insert before / after the selection                       |
| `I` / `A`               | Insert at the start / end of the line                     |
| `o` / `O`               | Open a new line below / above                             |
| `v`                     | Select mode: every motion extends the selection           |
| `:`                     | Command line (`:w`, `:q`, and the rest, listed below)     |
| `Space`                 | Space menu: files, search, language tools (wait for help) |
| `g`, `m`, `z`, `Ctrl-w` | Goto, match, view and window menus                        |

Press a menu key and wait: Helix shows what each next key does.

## Moving

| Key                  | Moves                                                 |
| -------------------- | ----------------------------------------------------- |
| `h` `j` `k` `l`      | Left, down, up, right                                 |
| `w` / `b` / `e`      | Next word start, previous word start, word end        |
| `W` / `B` / `E`      | The same, for whitespace-separated WORDS              |
| `f<c>` / `t<c>`      | To / up to the next `<c>` on the line (`F`, `T` back) |
| `gg` / `ge`          | First line / last line                                |
| `gh` / `gl` / `gs`   | Line start / line end / first non-blank               |
| `Ctrl-d` / `Ctrl-u`  | Half a page down / up                                 |
| `mm`                 | The matching bracket                                  |
| `Ctrl-o` / `Ctrl-i`  | Back / forward through where you've been              |
| `]d` `[d`, `]f` `[f` | Next / previous diagnostic, function                  |
| `]g` `[g`            | Next / previous changed hunk (git)                    |

Put a count first for more: `3w` selects across three words, `5j` moves five lines.

## Selecting

| Key               | Selects                                                    |
| ----------------- | ---------------------------------------------------------- |
| `x`               | The whole line; again for the next line too                |
| `%`               | The whole file                                             |
| `;`               | Collapse the selection to the cursor                       |
| `Alt-;`           | Flip which end of the selection the cursor is on           |
| `mi(` / `ma(`     | Inside / around the parentheses (also `"`, `[`, `{`, `<`)  |
| `mif` / `maf`     | Inside / around the function (tree-sitter knows your code) |
| `mic` / `mac`     | Inside / around the class or type                          |
| `Alt-o` / `Alt-i` | Grow / shrink the selection to the enclosing syntax node   |

## Many cursors

Helix edits every selection at once.
This is where it earns its keep.

| Key       | Does                                                          |
| --------- | ------------------------------------------------------------- |
| `C`       | Copy the cursor to the next line (`Alt-C` for the line above) |
| `s`       | Inside the selection, select every match of a regex           |
| `S`       | Split the selection on a regex                                |
| `Alt-s`   | Split the selection into one per line                         |
| `,`       | Keep only the primary selection                               |
| `Alt-,`   | Drop the primary selection                                    |
| `(` / `)` | Cycle which selection is primary                              |
| `&`       | Align the selections into a column                            |

To rename `foo` to `bar` across a block: select the block (`mif`), press `s`, type `foo`, press `Enter`, then `c` and type `bar`.
Every match changes together.
`Esc` and `,` to finish.

## Changing

| Key            | Does                                                       |
| -------------- | ---------------------------------------------------------- |
| `d`            | Delete the selection                                       |
| `c`            | Change: delete the selection and insert                    |
| `y`            | Yank (copy) the selection                                  |
| `p` / `P`      | Paste after / before                                       |
| `R`            | Replace the selection with what you yanked                 |
| `r<c>`         | Replace every selected character with `<c>`                |
| `u` / `U`      | Undo / redo                                                |
| `.`            | Repeat the last insert                                     |
| `>` / `<`      | Indent / unindent                                          |
| `J`            | Join lines                                                 |
| `~`            | Switch case (`` ` `` lowercase, `` Alt-` `` uppercase)     |
| `Ctrl-a`       | Increment the number under the cursor (`Ctrl-x` decrement) |
| `Ctrl-c`       | Comment or uncomment                                       |
| `ms(`          | Surround the selection with `()` (any pair works)          |
| `mr([` / `md(` | Replace `()` with `[]` / delete the surrounding `()`       |
| `Q` / `q`      | Record a macro / replay it                                 |

## Searching

| Key       | Does                                |
| --------- | ----------------------------------- |
| `/` / `?` | Search forward / backward (a regex) |
| `n` / `N` | Next / previous match               |
| `*`       | Search for what's selected          |
| `Space /` | Search every file in the project    |

## The Space menu

| Key       | Does                                            |
| --------- | ----------------------------------------------- |
| `Space f` | Open a file (fuzzy picker)                      |
| `Space e` | File explorer                                   |
| `Space b` | Switch buffer                                   |
| `Space g` | Changed files (git)                             |
| `Space s` | Symbols in this file (`Space S`: the workspace) |
| `Space d` | Diagnostics in this file (`Space D`: workspace) |
| `Space k` | Documentation for what's under the cursor       |
| `Space a` | Code actions                                    |
| `Space r` | Rename the symbol everywhere                    |
| `Space y` | Yank to the system clipboard                    |
| `Space p` | Paste from the system clipboard                 |
| `Space ?` | Every command, searchable                       |

Language tools: `gd` goes to the definition, `gr` lists references, `gy` goes to the type, `gi` to implementations.
They need a language server on your `PATH`.
`hx --health` shows which languages have one, and `hx --health python` shows the details for one language.

## Windows and buffers

| Key              | Does                            |
| ---------------- | ------------------------------- |
| `Ctrl-w v` / `s` | Split vertically / horizontally |
| `Ctrl-w h/j/k/l` | Move between splits             |
| `Ctrl-w q`       | Close the split                 |
| `gn` / `gp`      | Next / previous buffer          |
| `ga`             | The file you were just in       |

## The shell

| Key     | Does                                                |
| ------- | --------------------------------------------------- |
| `\|`    | Pipe each selection through a command, replacing it |
| `!`     | Insert a command's output before each selection     |
| `Alt-!` | Insert it after                                     |

Select a few lines and type `|sort` to sort them.

## Commands

| Command              | Does                                          |
| -------------------- | --------------------------------------------- |
| `:w` / `:wq` / `:q!` | Write / write and quit / quit without writing |
| `:o <file>`          | Open a file                                   |
| `:bc`                | Close the buffer                              |
| `:reload`            | Reload the file from disk                     |
| `:theme <name>`      | Try another theme for this session            |
| `:set <key> <value>` | Change a setting for this session             |
| `:config-open`       | Open your config                              |
| `:tutor`             | The tutorial again                            |

## Where your settings live

Hallow places Helix's config and the Estate theme with `./install`:

- `dotfiles/.config/helix/config.toml` becomes `~/.config/helix/config.toml`.
- `dotfiles/.config/helix/themes/estate.toml` becomes `~/.config/helix/themes/estate.toml`.

`./install` puts Hallow's copies back whenever you run it, so a change made in those files lasts only until then.
To change a setting for good, edit it in the Hallow repository and run `./install`.
To try one first, use `:set` or `:theme` in Helix.

## Coming from Vim

- Order flips: Vim's `dw` is Helix's `wd`. Select, then act.
- `x` selects a line; it doesn't delete a character. `d` deletes.
- Visual mode is `v`, but you rarely need it: most motions already select.
- `:s/a/b/g` doesn't exist. Use `%` (or a narrower selection), `s`, type the pattern, `Enter`, then `c` and the replacement.
- There are no plugins to install: language support, fuzzy finding and git hunks are built in.
