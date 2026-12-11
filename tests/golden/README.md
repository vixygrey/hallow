# Golden fixtures

These files record the exact bytes the Python version of Hallow produces. The Rust port is tested against them, so a machine set up by the Python version sees no churn after the switch: no rewritten receipts, no launchers turned into old wards, no archive app that looks out of date. See [Compatibility requirements](../../specs/rust-port.md#compatibility-requirements).

`generate.py` writes every file here except this README. It's temporary, and is deleted with the Python runtime at cutover (#139). The fixtures stay as regression tests.

## What's here

| File                         | What it records                                                                                                                                                                                                                                                                                                | Used by    |
| ---------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ---------- |
| `json-writer.json`           | `json.dumps` with sorted keys in Python's three styles: default separators (receipts), compact (spec identities), and `indent=2` plus a trailing newline (plans and reports). Covers escapes, empty containers, large integers, characters beyond the BMP, and key order.                                      | #111       |
| `shlex.json`                 | `shlex.quote` and `shlex.join` outputs.                                                                                                                                                                                                                                                                        | #111, #127 |
| `spec-digests.json`          | `deployment_spec()` per entry and architecture, plus the identity-version-0 digest of the whole entry. Synthetic cases cover raw, tar, and deb formats, per-architecture command overrides, `copies`, an empty `copies` map, path normalization, and non-ASCII names. Catalog cases cover every archive entry. | #119       |
| `launchers.json`             | `archives.wrappers()` launcher text for plain, quote-needing, and non-ASCII home directories, and for every catalog archive entry.                                                                                                                                                                             | #119, #129 |
| `receipts/*.json`            | Receipt bytes as `install()` writes them, for identity versions 1 and 0, an entry with `copies`, and non-ASCII paths. Launchers are hashed for the home `/home/vixen`.                                                                                                                                         | #119, #129 |
| `catalog-digest.txt`         | `catalog_digest()` of the current catalog and circles.                                                                                                                                                                                                                                                         | #113       |
| `plans/*.json`, `plans.json` | `--plan-out` bytes for two selections, and the arguments and pinned machine that produced them.                                                                                                                                                                                                                | #121       |

## Regenerating

```sh
python3 tests/golden/generate.py          # rewrite the fixtures
python3 tests/golden/generate.py --check  # what ./scripts/verify runs
```

`./scripts/verify` fails if any fixture differs from what the Python code produces now. Plans run `setup.py` in a child process with the architecture (`x86_64`), platform (`linux`), Ryoku detection (`false`), an empty home, and an empty `PATH` pinned, so the bytes don't depend on the machine that generates them.

## When fixtures may change

- **Catalog or circle edits** change `catalog-digest.txt`, the plans, and the catalog cases in `spec-digests.json` and `launchers.json`. Regenerate and commit them with the catalog change.
- **Dotfile edits** change `plans/theme-only.json`. Regenerate and commit with the dotfile change.
- **Anything else is a compatibility change.** If a synthetic case, a receipt, or the JSON and shell-quoting outputs change, the Python version's on-disk format has changed, and the Rust port must change with it. Say so in the commit message.

The files are byte-exact. `.prettierignore` keeps Prettier away from them, and `.gitattributes` keeps git from converting line endings.
