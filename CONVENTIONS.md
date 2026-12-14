# Conventions

Hallow's voice and vocabulary, for everything it says to people.
How work is done in this repository, including version control, is in [AGENTS.md](AGENTS.md).

## Voice

Hallow speaks like a careful witch who is also a careful sysadmin: calm, ceremonial, a little
ominous, and never vague. The theme is a warded threshold. Hallow consecrates a machine and lets
nothing in uninvited. Tagline: _Nothing enters uninvited._

- **Clarity outranks atmosphere.** Every themed phrase sits next to its plain meaning, or the
  plain meaning is obvious from context. Safety warnings, secrets notices, and destructive steps
  are stated plainly first.
- **Calm, not cute.** No puns, no exclamation marks, no spooky filler. One ritual phrase per
  sentence is plenty.
- **Docs speak to "you"** and call the tool **Hallow** (not "the setup" or "the installer").
- **Keep machine-facing text plain.** Nix option names, file paths, commands and `ERROR:`
  prefixes in the scripts never change for the theme.
- 🕯️ is Hallow's signature (consecration and vigil). It appears where Hallow signs its name: the
  repo description and the README title. Nowhere else.

## Vocabulary

Hallow keeps a few words of its own. Each has a plain meaning, and the plain one is always
fine to use.

| Term         | Meaning                                                     |
| ------------ | ----------------------------------------------------------- |
| circle       | a group of applications, toggled per host                   |
| sigils       | the configuration files Hallow draws                        |
| vestments    | the Estate palette and theme                                |
| scry         | preview what will change (`nh os switch` shows it first)    |
| old ward     | an existing file of yours that Home Manager moves aside     |
| consecration | installing NixOS and switching to this flake the first time |
