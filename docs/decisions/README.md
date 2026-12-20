# Decision records

Each file records Hallow's current decision on one topic, in the format Muniment's [decision-records](https://github.com/vixygrey/muniment/blob/main/docs/decisions/decision-records.md) sets out.
The rules every repository on the estate follows are estate-wide and live in [Muniment's decision records](https://github.com/vixygrey/muniment/tree/main/docs/decisions); Hallow keeps no copy.
Write a record only for a decision above the threshold that record sets: copy [_template.md](_template.md) to `<topic>.md`, then run `hedgewitch tend --index` to write its row in the table below, which Hedgewitch generates.

<!-- tend:topics -->

| Topic | Area | Scope | Status |
| :--- | :--- | :--- | :--- |
| [The desktop](desktop.md) | desktop | repo | Accepted |
| [Flake inputs](flake-lock.md) | flake | repo | Accepted |
| [Host hardening](host-hardening.md) | hosts | repo | Accepted |
| [Package sources](package-sources.md) | packages | repo | Accepted |
| [The palette](palette.md) | theme | repo | Accepted |
| [The sandbox](sandbox.md) | sandbox | repo | Accepted |
| [Themed vocabulary](themed-vocabulary.md) | voice | repo | Accepted |
| [Unfree packages](unfree-packages.md) | packages | repo | Accepted |

<!-- /tend:topics -->

## Former numbers

Hallow's numbered records, and the topic each now lives in.
Each link in the first column is the record's last text.

| Former record                                                                                                                                            | Topic                                                                                                                         |
| :------------------------------------------------------------------------------------------------------------------------------------------------------- | :---------------------------------------------------------------------------------------------------------------------------- |
| [ADR-0001](https://github.com/vixygrey/hallow/blob/19a098a90da6614dac76b2b60c8a5886fb422e0a/docs/decisions/0001-record-decisions.md)                     | Muniment's [decision-records](https://github.com/vixygrey/muniment/blob/main/docs/decisions/decision-records.md), estate-wide |
| [ADR-0002](https://github.com/vixygrey/hallow/blob/19a098a90da6614dac76b2b60c8a5886fb422e0a/docs/decisions/0002-plain-meaning-beside-the-theme.md)       | [Themed vocabulary](themed-vocabulary.md)                                                                                     |
| [ADR-0003](https://github.com/vixygrey/hallow/blob/19a098a90da6614dac76b2b60c8a5886fb422e0a/docs/decisions/0003-ryoku-owns-the-desktop.md)               | [The desktop](desktop.md)                                                                                                     |
| [ADR-0004](https://github.com/vixygrey/hallow/blob/19a098a90da6614dac76b2b60c8a5886fb422e0a/docs/decisions/0004-unfree-packages-by-name.md)              | [Unfree packages](unfree-packages.md)                                                                                         |
| [ADR-0005](https://github.com/vixygrey/hallow/blob/19a098a90da6614dac76b2b60c8a5886fb422e0a/docs/decisions/0005-rebase-merge-only.md)                    | Muniment's [landing](https://github.com/vixygrey/muniment/blob/main/docs/decisions/landing.md), estate-wide                   |
| [ADR-0006](https://github.com/vixygrey/hallow/blob/19a098a90da6614dac76b2b60c8a5886fb422e0a/docs/decisions/0006-ryoku-files-by-ryokus-own-mechanisms.md) | [The desktop](desktop.md)                                                                                                     |
| [ADR-0007](https://github.com/vixygrey/hallow/blob/19a098a90da6614dac76b2b60c8a5886fb422e0a/docs/decisions/0007-land-workflow.md)                        | Muniment's [landing](https://github.com/vixygrey/muniment/blob/main/docs/decisions/landing.md), estate-wide                   |
| [ADR-0008](https://github.com/vixygrey/hallow/blob/19a098a90da6614dac76b2b60c8a5886fb422e0a/docs/decisions/0008-host-hardening.md)                       | [Host hardening](host-hardening.md)                                                                                           |
| [ADR-0009](https://github.com/vixygrey/hallow/blob/19a098a90da6614dac76b2b60c8a5886fb422e0a/docs/decisions/0009-palette-from-gildframe.md)               | [The palette](palette.md)                                                                                                     |
| [ADR-0010](https://github.com/vixygrey/hallow/blob/19a098a90da6614dac76b2b60c8a5886fb422e0a/docs/decisions/0010-sandbox.md)                              | [The sandbox](sandbox.md)                                                                                                     |
| [ADR-0011](https://github.com/vixygrey/hallow/blob/19a098a90da6614dac76b2b60c8a5886fb422e0a/docs/decisions/0011-no-opensnitch.md)                        | [Host hardening](host-hardening.md)                                                                                           |
| [ADR-0012](https://github.com/vixygrey/hallow/blob/19a098a90da6614dac76b2b60c8a5886fb422e0a/docs/decisions/0012-committed-flake-lock.md)                 | [Flake inputs](flake-lock.md)                                                                                                 |
| [ADR-0013](https://github.com/vixygrey/hallow/blob/19a098a90da6614dac76b2b60c8a5886fb422e0a/docs/decisions/0013-sandbox-metadata-homes-sockets.md)       | [The sandbox](sandbox.md)                                                                                                     |
| [ADR-0014](https://github.com/vixygrey/hallow/blob/19a098a90da6614dac76b2b60c8a5886fb422e0a/docs/decisions/0014-merge-commits.md)                        | Muniment's [landing](https://github.com/vixygrey/muniment/blob/main/docs/decisions/landing.md), estate-wide                   |
| [ADR-0015](https://github.com/vixygrey/hallow/blob/19a098a90da6614dac76b2b60c8a5886fb422e0a/docs/decisions/0015-git-alone.md)                            | Muniment's [version-control](https://github.com/vixygrey/muniment/blob/main/docs/decisions/version-control.md), estate-wide   |
| [ADR-0016](https://github.com/vixygrey/hallow/blob/19a098a90da6614dac76b2b60c8a5886fb422e0a/docs/decisions/0016-pin-ryoku-to-a-commit.md)                | [The desktop](desktop.md)                                                                                                     |
| [ADR-0018](https://github.com/vixygrey/hallow/blob/19a098a90da6614dac76b2b60c8a5886fb422e0a/docs/decisions/0018-noctalia-on-hyprland.md)                 | [The desktop](desktop.md)                                                                                                     |
| [ADR-0019](https://github.com/vixygrey/hallow/blob/19a098a90da6614dac76b2b60c8a5886fb422e0a/docs/decisions/0019-unsigned-lock-updates.md)                | [Flake inputs](flake-lock.md)                                                                                                 |
