# Decision records

Each record captures one design decision: its context, the decision, and its consequences.
Documents cite records by their id, for example "ADR-0001".
An accepted record changes only through a new one that supersedes it.
To add one, copy [0000-template.md](0000-template.md) to the next number and add a row below.

| ADR                                                  | Decision                                                                                                                                      | Status                                                             |
| :--------------------------------------------------- | :-------------------------------------------------------------------------------------------------------------------------------------------- | :----------------------------------------------------------------- |
| [0001](0001-record-decisions.md)                     | Hallow records its design decisions as numbered ADRs                                                                                          | Accepted                                                           |
| [0002](0002-plain-meaning-beside-the-theme.md)       | Hallow keeps a small themed vocabulary, and every themed word has its plain meaning beside it                                                 | Accepted                                                           |
| [0003](0003-ryoku-owns-the-desktop.md)               | Ryoku owns the desktop and its files, and Hallow lays its changes over them through user_edits                                                | Superseded by [0006](0006-ryoku-files-by-ryokus-own-mechanisms.md) |
| [0004](0004-unfree-packages-by-name.md)              | Unfree packages are allowed only by name, through hallow.unfree                                                                               | Accepted                                                           |
| [0005](0005-rebase-merge-only.md)                    | Pull requests merge with rebase-merge only, and every commit is atomic                                                                        | Superseded by [0007](0007-land-workflow.md)                        |
| [0006](0006-ryoku-files-by-ryokus-own-mechanisms.md) | Hallow delivers each file Ryoku also manages through the mechanism Ryoku provides for that kind of file                                       | Accepted                                                           |
| [0007](0007-land-workflow.md)                        | Pull requests land through the estate's Land workflow, and every commit is atomic                                                             | Accepted                                                           |
| [0008](0008-host-hardening.md)                       | Every host runs a default-deny nftables firewall and a fixed kernel, sysctl, journald and coredump hardening set; the skip list is deliberate | Accepted                                                           |
| [0009](0009-palette-from-gildframe.md)               | `theme/palette.json` is Gildframe's output for `estate.kdl`, and CI builds Gildframe from source to check it                                  | Accepted                                                           |
| [0010](0010-sandbox.md)                              | OMP and untrusted builds run in a bubblewrap sandbox that sees only the project and what the tool needs                                       | Accepted                                                           |
| [0011](0011-no-opensnitch.md)                        | Hallow doesn't run OpenSnitch; outbound traffic stays open, and the sandbox keeps credentials from untrusted code                             | Accepted                                                           |
| [0012](0012-committed-flake-lock.md)                 | `flake.lock` is committed, and input updates land as reviewed changes                                                                         | Accepted                                                           |
