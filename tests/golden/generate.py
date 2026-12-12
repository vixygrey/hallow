#!/usr/bin/env python3
"""Generate the golden fixtures the Rust port is tested against (#110).

Every fixture records bytes the Python implementation produces today: receipts,
deployment spec digests, launchers, the catalog digest, plan documents, and the
JSON and shell-quoting rules behind them. The Rust code must reproduce them
exactly, or machines set up by the Python version would see churn.

This script is temporary. It is deleted with the Python runtime at cutover
(#139); the fixtures it wrote stay as regression tests.

Usage:
    python3 tests/golden/generate.py          # rewrite the fixtures
    python3 tests/golden/generate.py --check  # fail if any fixture is stale
"""

import json
import shlex
import subprocess
import sys
import tempfile
from pathlib import Path
from unittest.mock import patch

GOLDEN = Path(__file__).resolve().parent
ROOT = GOLDEN.parents[1]
sys.path.insert(0, str(ROOT))
sys.dont_write_bytecode = True

import archives  # noqa: E402
import setup  # noqa: E402
from safe_files import digest  # noqa: E402

ARCHITECTURES = ("x86_64", "aarch64")
HOME = Path("/home/vixen")
# Files in this directory the generator does not write.
HANDWRITTEN = {"README.md", "generate.py"}


def document(value) -> bytes:
    """A fixture file: pretty, sorted, ASCII-only, with a trailing newline."""
    return (json.dumps(value, indent=2, sort_keys=True) + "\n").encode()


def on(architecture: str):
    return patch.object(archives, "machine_arch", return_value=architecture)


def sha(label: str) -> str:
    return digest(label.encode())


# JSON writer: the three styles Hallow writes, over values chosen for edge cases.
JSON_VALUES = {
    "nested-and-sorted": {"b": 1, "a": [1, 2, {"d": None, "c": True}], "e": False},
    "empty-containers": {"object": {}, "list": [], "nested": [{}, []]},
    "integers": [0, -1, 493, 2**53 + 1, 2**63],
    "escapes": ['quote " backslash \\ slash /', "tab\tnewline\ncr\r", "\x00\x01\x1f\x7f"],
    "unicode": ["café", "zoë", "  ", "🕯️ candle", "\U0001f600 beyond the BMP"],
    # Python sorts keys by code point; UTF-16 order would put the emoji first.
    "key-order": {"￿": 1, "\U0001f600": 2, "a": 3, "B": 4, "": 5, "é": 6},
    "top-level-string": "plain",
}


def json_writer() -> list[dict]:
    return [
        {
            "name": name,
            "value": value,
            "default": json.dumps(value, sort_keys=True),
            "compact": json.dumps(value, sort_keys=True, separators=(",", ":")),
            "indent2": json.dumps(value, indent=2, sort_keys=True) + "\n",
        }
        for name, value in JSON_VALUES.items()
    ]


# shlex: quote() for launchers, join() for echoed commands.
QUOTE_INPUTS = [
    "",
    "plain",
    "a b",
    "it's",
    "/home/o'brien/My Apps/bin/tool",
    "/home/zoë/bin/tool",
    "a@b%c+d=e:f,g./h-i_j",
    "$HOME",
    "~",
    "*",
    "line\nbreak",
    "'",
]
JOIN_INPUTS = [
    ["sudo", "pacman", "-S", "--needed", "aws-cli-v2"],
    ["pnpm", "add", "--global", "prettier@3.9.10"],
    ["uv", "tool", "install", "--python", "3.14", "cheznav==0.3.0"],
    ["echo", "it's", "a b", ""],
    [],
]


def shell() -> dict:
    return {
        "quote": [{"input": value, "output": shlex.quote(value)} for value in QUOTE_INPUTS],
        "join": [{"input": value, "output": shlex.join(value)} for value in JOIN_INPUTS],
    }


# repr(): error messages quote user-supplied paths the way Python does.
REPR_INPUTS = [
    "../escape",
    "",
    "it's",
    'say "hi"',
    'it\'s "both"',
    "back\\slash",
    "tab\tline\ncr\r",
    "\x00\x1f\x7f",
    "café zoë",
    "\xa0\xad\x85",
    "\u2028\u2029\u200b\ufeff",
    "\ue000",
    "🕯️ \U0001f600",
    "\U000f0000",
]


def python_repr() -> list[dict]:
    return [{"input": value, "output": repr(value)} for value in REPR_INPUTS]


# Synthetic archive entries: one per identity rule deployment_spec() has.
def artifact(label: str, **extra) -> dict:
    return {"url": f"https://example.invalid/{label}", "sha256": sha(label), **extra}


def synthetic_entries() -> dict[str, dict]:
    def entry(identifier: str, artifacts: dict, **extra) -> dict:
        return {
            "id": identifier,
            "name": identifier,
            "method": "archive",
            "package": identifier,
            "version": "1.2.3",
            "source": "https://example.invalid/docs",
            "notes": "Golden fixture.",
            "third_party": True,
            "artifacts": artifacts,
            **extra,
        }

    both = lambda label, **extra: {  # noqa: E731
        architecture: artifact(f"{label}-{architecture}", **extra) for architecture in ARCHITECTURES
    }
    return {
        "raw": entry(
            "raw-tool",
            both("raw", format="raw", filename="raw-tool"),
            commands={"raw-tool": "raw-tool"},
        ),
        "tar": entry("tar-tool", both("tar"), commands={"tar-tool": "tar-tool/bin/tar-tool"}),
        "deb": entry(
            "deb-tool",
            both("deb", format="deb"),
            commands={"deb-tool": "usr/local/deb-tool/bin/deb-tool"},
        ),
        "architecture-command-override": entry(
            "override-tool",
            {
                "x86_64": artifact("override-x86_64", commands={"tool": "x86_64/bin/tool"}),
                "aarch64": artifact("override-aarch64"),
            },
            commands={"tool": "bin/tool"},
        ),
        "copies": entry(
            "copies-tool",
            both("copies"),
            commands={"granted": "granted", "assumego": "assumego"},
            copies={"assumego": "granted"},
        ),
        # An empty copies map is treated as absent: the identity has no copies key.
        "empty-copies": entry(
            "empty-copies-tool", both("empty"), commands={"tool": "tool"}, copies={}
        ),
        # Members are normalized by Path(): "./bin//tool/" becomes "bin/tool".
        "normalized-members": entry(
            "normalized-tool",
            both("normalized", format="raw", filename="./bin//tool/"),
            commands={"tool": "./bin//tool/"},
        ),
        "non-ascii": entry(
            "unicode-tool",
            both("unicode"),
            commands={"café": "bin/café-🕯️", "plain": "bin/plain"},
        ),
    }


def catalog_archives() -> list[dict]:
    return [entry for entry in setup.catalog() if entry["method"] == "archive"]


def spec_case(name: str, source: str, entry: dict, architecture: str) -> dict:
    with on(architecture):
        return {
            "name": name,
            "source": source,
            "architecture": architecture,
            "entry": entry,
            "spec": archives.deployment_spec(entry),
            # Receipts without spec_version (identity version 0) hash the whole entry.
            "legacy_spec": digest(json.dumps(entry, sort_keys=True).encode()),
        }


def spec_digests() -> list[dict]:
    cases = [
        spec_case(name, "synthetic", entry, architecture)
        for name, entry in synthetic_entries().items()
        for architecture in ARCHITECTURES
    ]
    cases += [
        spec_case(entry["id"], "catalog", entry, architecture)
        for entry in catalog_archives()
        for architecture in ARCHITECTURES
        if architecture in entry["artifacts"]
    ]
    return cases


def launcher_case(name: str, source: str, entry: dict, architecture: str, home: Path) -> dict:
    with on(architecture):
        launchers = archives.wrappers(entry, home)
    return {
        "name": name,
        "source": source,
        "architecture": architecture,
        "home": str(home),
        "entry": entry,
        "launchers": {path: data.decode() for path, data in launchers.items()},
    }


def launchers() -> list[dict]:
    synthetic = synthetic_entries()
    cases = [
        launcher_case(f"{name}-{home_name}", "synthetic", synthetic[name], "x86_64", home)
        for name in ("tar", "architecture-command-override", "copies", "non-ascii")
        for home_name, home in (
            ("plain-home", HOME),
            ("quoted-home", Path("/home/o'brien/My Apps")),
            ("non-ascii-home", Path("/home/zoë")),
        )
    ]
    cases.append(
        launcher_case(
            "architecture-command-override-aarch64",
            "synthetic",
            synthetic["architecture-command-override"],
            "aarch64",
            HOME,
        )
    )
    cases += [
        launcher_case(entry["id"], "catalog", entry, architecture, HOME)
        for entry in catalog_archives()
        for architecture in ARCHITECTURES
        if architecture in entry["artifacts"]
    ]
    return cases


def receipt(entry: dict, architecture: str, payload: dict[str, tuple[bytes, int]]) -> dict:
    """The receipt install() writes for this payload, with launchers under HOME."""
    with on(architecture):
        base = f".local/share/hallow/apps/{entry['id']}/{entry['version']}"
        files = {
            f"{base}/{name}": {"sha256": digest(data), "mode": mode}
            for name, (data, mode) in payload.items()
        }
        for name, data in archives.wrappers(entry, HOME).items():
            files[name] = {"sha256": digest(data), "mode": 0o755}
        return {
            "sha256": archives.artifact_for(entry)["sha256"],
            "spec_version": archives.SPEC_VERSION,
            "spec": archives.deployment_spec(entry),
            "files": files,
        }


def receipts() -> dict[str, bytes]:
    synthetic = synthetic_entries()
    executable = (b"#!/bin/sh\nexit 0\n", 0o755)
    version_1 = receipt(synthetic["tar"], "x86_64", {"tar-tool/bin/tar-tool": executable})
    copies = receipt(synthetic["copies"], "x86_64", {"granted": executable, "assumego": executable})
    non_ascii = receipt(
        synthetic["non-ascii"],
        "x86_64",
        {"bin/café-🕯️": executable, "bin/plain": executable, "share/zoë.txt": (b"z\n", 0o600)},
    )
    # Identity version 0: no spec_version key, and spec hashes the whole entry.
    version_0 = dict(version_1)
    del version_0["spec_version"]
    version_0["spec"] = digest(json.dumps(synthetic["tar"], sort_keys=True).encode())
    return {
        f"receipts/{name}.json": archives._receipt_bytes(value)
        for name, value in {
            "version-1": version_1,
            "version-0": version_0,
            "copies": copies,
            "non-ascii": non_ascii,
        }.items()
    }


# Plans: run setup.py in a child process with the machine pinned, so the bytes do
# not depend on where the generator runs.
PLANS = {
    "apps-only-omp": ["--apps-only", "--only", "omp", "--trust", "omp"],
    "theme-only": ["--theme-only"],
}
PINNED = """
import sys
from unittest.mock import patch
sys.path.insert(0, sys.argv[1])
import archives, setup
with patch.object(archives, "machine_arch", return_value="x86_64"), \\
        patch.object(setup, "ryoku_cachyos", return_value=False), \\
        patch.object(sys, "platform", "linux"):
    sys.exit(setup.main(sys.argv[2:]))
"""


def plans() -> dict[str, bytes]:
    outputs = {}
    for name, arguments in PLANS.items():
        with tempfile.TemporaryDirectory(prefix="hallow-golden-") as temporary:
            home = Path(temporary) / "home"
            empty = Path(temporary) / "bin"
            home.mkdir()
            empty.mkdir()
            plan = Path(temporary) / "plan.json"
            result = subprocess.run(
                [sys.executable, "-B", "-c", PINNED, str(ROOT), *arguments]
                + ["--format", "json", "--plan-out", str(plan)],
                env={"HOME": str(home), "PATH": str(empty)},
                capture_output=True,
                check=False,
            )
            if result.returncode != 0 or not plan.exists():
                raise SystemExit(
                    f"Plan {name} failed ({result.returncode}): {result.stderr.decode()}"
                )
            outputs[f"plans/{name}.json"] = plan.read_bytes()
    outputs["plans.json"] = document(
        {
            name: {
                "arguments": arguments,
                "home": "empty temporary directory",
                "path": "empty directory (no package managers)",
                "preflight": {
                    "architecture": "x86_64",
                    "is_ryoku_cachyos": False,
                    "platform": "linux",
                },
            }
            for name, arguments in PLANS.items()
        }
    )
    return outputs


def fixtures() -> dict[str, bytes]:
    return {
        "json-writer.json": document(json_writer()),
        "shlex.json": document(shell()),
        "repr.json": document(python_repr()),
        "spec-digests.json": document(spec_digests()),
        "launchers.json": document(launchers()),
        "catalog-digest.txt": (setup.catalog_digest() + "\n").encode(),
        **receipts(),
        **plans(),
    }


def on_disk() -> set[str]:
    return {
        str(path.relative_to(GOLDEN))
        for path in GOLDEN.rglob("*")
        if path.is_file() and path.name not in HANDWRITTEN and "__pycache__" not in path.parts
    }


def main(argv: list[str]) -> int:
    if argv not in ([], ["--check"]):
        print(__doc__.strip().splitlines()[-2:], file=sys.stderr)
        return 2
    expected = fixtures()
    if argv == ["--check"]:
        stale = sorted(
            name
            for name in set(expected) | on_disk()
            if not (GOLDEN / name).is_file()
            or name not in expected
            or (GOLDEN / name).read_bytes() != expected[name]
        )
        if stale:
            print("Golden fixtures are stale: " + ", ".join(stale), file=sys.stderr)
            print("Regenerate them with: python3 tests/golden/generate.py", file=sys.stderr)
            return 1
        return 0
    for name in on_disk() - set(expected):
        (GOLDEN / name).unlink()
    for name, data in expected.items():
        path = GOLDEN / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(data)
    print(f"Wrote {len(expected)} golden fixtures to {GOLDEN.relative_to(ROOT)}/")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
