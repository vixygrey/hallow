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

import contextlib
import difflib
import io
import json
import shlex
import subprocess
import sys
import tempfile
from pathlib import Path
from types import SimpleNamespace
from unittest.mock import patch

GOLDEN = Path(__file__).resolve().parent
ROOT = GOLDEN.parents[1]
sys.path.insert(0, str(ROOT))
sys.dont_write_bytecode = True

import archives  # noqa: E402
import setup  # noqa: E402
from safe_files import SafetyError, digest  # noqa: E402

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


# difflib.get_close_matches, as "did you mean" suggestions use it.
def alias_map() -> dict[str, str]:
    """The alias map main() builds: every ID, name, and alias, lowercased."""
    aliases = {}
    for entry in setup.catalog():
        for name in [entry["id"], entry["name"], *entry.get("aliases", [])]:
            aliases[name.lower().strip()] = entry["id"]
    return aliases


def close_matches() -> list[dict]:
    aliases = sorted(alias_map())
    circles = list(setup.profiles(setup.catalog()))
    long_word = "a" * 150 + "b" * 100
    cases = [
        ("mcro", aliases, 1, 0.6),
        ("mcro", aliases, 3, 0.6),
        ("granteed", aliases, 3, 0.6),
        ("zzzzzzzzzzz", aliases, 3, 0.6),
        ("develper", circles, 1, 0.6),
        ("ab", ["ac", "ad", "ae", "ab"], 3, 0.0),
        ("ab", ["ac", "ad", "ae"], 2, 0.5),
        ("Micro", ["micro", "MICRO", "Micro"], 3, 0.0),
        ("", ["", "a"], 2, 0.0),
        ("zoë", ["zoe", "zoë!", "zoey"], 3, 0.5),
        (long_word, [long_word[:-1], "b" * 100 + "a" * 150, "ab" * 125], 3, 0.0),
    ]
    return [
        {
            "word": word,
            "possibilities": possibilities,
            "n": n,
            "cutoff": cutoff,
            "result": difflib.get_close_matches(word, possibilities, n=n, cutoff=cutoff),
        }
        for word, possibilities, n, cutoff in cases
    ]


def suggestions() -> list[dict]:
    aliases = alias_map()
    circles = {name: name for name in setup.profiles(setup.catalog())}
    cases = [
        ("aliases", ["mcro"]),
        ("aliases", ["mcro", "zzzzzzzzzzz", "granteed", "lazygit"]),
        ("aliases", ["zzzzzzzzzzz"]),
        ("circles", ["develper", "termnal", "it's"]),
    ]
    return [
        {
            "candidates": kind,
            "unknown": unknown,
            "hint": setup.suggest(set(unknown), aliases if kind == "aliases" else circles),
        }
        for kind, unknown in cases
    ]


# catalog(): every validation rule, applied to a small valid catalog with one
# change each, and the exact error Python raises.
def base_catalog() -> list[dict]:
    common = {"notes": "Golden fixture.", "third_party": False}
    return [
        {
            "id": "demo",
            "name": "Demo",
            "method": "pacman",
            "package": "demo",
            "source": "https://example.invalid/demo",
            "aliases": ["demo-alias"],
            **common,
        },
        {
            "id": "tool",
            "name": "Tool",
            "method": "archive",
            "package": "tool",
            "version": "1.0.0",
            "source": "https://example.invalid/tool",
            "artifacts": {
                architecture: artifact(f"tool-{architecture}") for architecture in ARCHITECTURES
            },
            "commands": {"tool": "bin/tool"},
            "copies": {"tool-copy": "bin/tool"},
            **common,
            "third_party": True,
        },
        {
            "id": "js",
            "name": "JS",
            "method": "pnpm",
            "package": "js-tool",
            "version": "2.0.0",
            "command": "js",
            "source": "https://example.invalid/js",
            **common,
        },
    ]


BASE_PROFILES = {"base": ["demo", "tool"], "extra": ["js"]}


def catalog_error_cases() -> list[tuple[str, object, object]]:
    """(name, change to the catalog, profiles); a change edits a fresh base copy."""

    def edit(index: int, **fields):
        def apply(entries):
            for key, value in fields.items():
                if value is DELETE:
                    del entries[index][key]
                else:
                    entries[index][key] = value

        return apply

    def edit_artifact(**fields):
        def apply(entries):
            entries[1]["artifacts"]["x86_64"].update(fields)

        return apply

    def add(entry):
        return lambda entries: entries.append(entry)

    second_tool = {**base_catalog()[1], "id": "tool2", "name": "Tool2", "copies": {}}
    return [
        ("valid", None, BASE_PROFILES),
        ("missing-field", edit(0, notes=DELETE), BASE_PROFILES),
        ("third-party-not-bool", edit(0, third_party="yes"), BASE_PROFILES),
        ("source-not-https", edit(0, source="http://example.invalid/demo"), BASE_PROFILES),
        ("unsupported-method", edit(0, method="brew"), BASE_PROFILES),
        ("versioned-without-version", edit(2, version=DELETE), BASE_PROFILES),
        ("invalid-version", edit(2, version="-1"), BASE_PROFILES),
        ("name-collides-with-id", edit(2, name="Demo"), BASE_PROFILES),
        ("blank-alias", edit(0, aliases=[" "]), BASE_PROFILES),
        ("archive-missing-architecture", lambda e: e[1]["artifacts"].pop("aarch64"), BASE_PROFILES),
        (
            "unsupported-architecture",
            edit(0, artifacts={"riscv64": artifact("riscv")}),
            BASE_PROFILES,
        ),
        ("artifact-not-https", edit_artifact(url="http://example.invalid/tool"), BASE_PROFILES),
        ("artifact-bad-sha256", edit_artifact(sha256="ABC"), BASE_PROFILES),
        ("duplicate-command", add(second_tool), {**BASE_PROFILES, "extra": ["js", "tool2"]}),
        ("unsafe-command-member", edit(1, commands={"tool": "../tool"}), BASE_PROFILES),
        ("runtime-libs-on-pnpm", edit(2, runtime_libs=["openssl"]), BASE_PROFILES),
        ("invalid-runtime-lib", edit(0, runtime_libs=["Not Valid!"]), BASE_PROFILES),
        ("profiles-not-an-object", None, []),
        ("profiles-empty", None, {}),
        ("profile-invalid-name", None, {"Base": ["demo"], "extra": ["js"]}),
        ("profile-empty-members", None, {"base": [], "extra": ["js"]}),
        ("profile-duplicate-members", None, {"base": ["demo", "demo"]}),
        ("profile-members-not-a-list", None, {"base": "demo"}),
        ("profile-uses-alias", None, {"base": ["demo-alias"]}),
        ("profile-uses-name", None, {"base": ["Tool"]}),
        ("profile-unknown-member", None, {"base": ["missing"]}),
        ("invalid-id", edit(0, id="Demo", name="Demo app"), {"base": ["Demo"]}),
        ("duplicate-id", add(base_catalog()[0]), BASE_PROFILES),
        ("empty-package", edit(0, package=""), BASE_PROFILES),
        ("package-starts-with-dash", edit(0, package="-demo"), BASE_PROFILES),
        ("package-with-whitespace", edit(0, package="de mo"), BASE_PROFILES),
        ("package-with-unit-separator", edit(0, package="de\x1fmo"), BASE_PROFILES),
        ("pnpm-without-command", edit(2, command=DELETE), BASE_PROFILES),
        ("pnpm-invalid-command", edit(2, command="js tool"), BASE_PROFILES),
        ("unsupported-format", edit_artifact(format="zip"), BASE_PROFILES),
        ("raw-unsafe-filename", edit_artifact(format="raw", filename="/etc/tool"), BASE_PROFILES),
        ("invalid-command-name", edit(1, commands={"bad name": "bin/tool"}), BASE_PROFILES),
        ("copies-on-pacman", edit(0, copies={"a": "b"}), BASE_PROFILES),
        ("copies-not-a-map", edit(1, copies=["tool-copy"]), BASE_PROFILES),
        ("copy-of-itself", edit(1, copies={"bin/tool": "bin/tool"}), BASE_PROFILES),
        ("copy-unsafe-name", edit(1, copies={"../tool": "bin/tool"}), BASE_PROFILES),
    ]


DELETE = object()


def catalog_errors() -> list[dict]:
    cases = []
    for name, change, profile_values in catalog_error_cases():
        entries = base_catalog()
        if change is not None:
            change(entries)
        catalog_text = json.dumps(entries, indent=2)
        profiles_text = json.dumps(profile_values, indent=2)
        with tempfile.TemporaryDirectory(prefix="hallow-golden-") as temporary:
            root = Path(temporary)
            (root / "catalog").mkdir()
            (root / "catalog/core.json").write_text(catalog_text)
            (root / "profiles.json").write_text(profiles_text)
            with (
                patch.object(setup, "ROOT", root),
                patch.object(setup, "PROFILE_PATH", root / "profiles.json"),
            ):
                try:
                    result = {"entries": len(setup.catalog())}
                except SafetyError as error:
                    result = {"error": str(error)}
        cases.append({"name": name, "catalog": catalog_text, "profiles": profiles_text, **result})
    return cases


# Command-line combination rules: the message parser.error() prints for each
# conflicting argument list, or None when the arguments are accepted. Runs
# setup.py without a terminal, an empty PATH, and an empty home. Accepted cases
# must stay read-only: never --apply.
CLI_CASES = [
    ["--interactive"],
    ["-i", "--doctor"],
    ["--scry", ".zshrc", "--bind"],
    ["--diff", ".zshrc", "--format", "json"],
    ["--diff", ".zshrc", "--replace", ".zshrc"],
    ["--diff", ".zshrc", "--completion", "bash"],
    ["--diff", ".zshrc", "--grimoire"],
    ["--validate-catalog", "--format", "text"],
    ["--validate-catalog", "--summon", "micro"],
    ["--validate-catalog", "--apply"],
    ["--validate-catalog", "--quiet"],
    ["--apply-plan", "plan.json", "--format", "json"],
    ["--bind-plan", "plan.json", "--only", "micro"],
    ["--bind-plan", "plan.json", "--apply"],
    ["--vigil", "--bind"],
    ["--status", "--replace", ".zshrc"],
    ["--status", "--inscribe", "plan.json"],
    ["--divine", "--summon", "micro"],
    ["--doctor", "--apps-only"],
    ["--doctor", "--status"],
    ["--plan-out", "plan.json"],
    ["--inscribe", "plan.json", "--format", "text"],
    ["--only", ""],
    ["--summon", " , "],
    ["--profile", ","],
    ["--desktop", "--apps-only"],
    ["--fixed-theme", "--apps-only"],
    ["--theme-only", "--only", "micro"],
    ["--theme-only", "--invite", "omp"],
    ["--theme-only", "--circle", "terminal"],
    ["--theme-only", "--banish", "micro"],
    ["--list"],
    ["--grimoire", "--format", "json"],
    ["--doctor", "--format", "json"],
    ["--validate-catalog"],
    ["--status", "--format", "json", "--apps-only", "--only", "omp", "--trust", "omp"],
    ["--apps-only", "--only", "omp", "--trust", "omp", "--quiet"],
    ["--quiet", "--quiet", "--list"],
    ["--format", "text", "--format", "json", "--grimoire"],
    ["--only", "micro,zellij", "--only", "glow", "--skip", "zellij", "--format", "json"],
]


def cli_errors() -> list[dict]:
    cases = []
    for arguments in CLI_CASES:
        with tempfile.TemporaryDirectory(prefix="hallow-golden-") as temporary:
            home = Path(temporary) / "home"
            empty = Path(temporary) / "bin"
            home.mkdir()
            empty.mkdir()
            result = subprocess.run(
                [sys.executable, "-B", str(ROOT / "setup.py"), *arguments],
                env={"HOME": str(home), "PATH": str(empty)},
                stdin=subprocess.DEVNULL,
                capture_output=True,
                text=True,
                check=False,
                cwd=temporary,
            )
        prefix = "setup.py: error: "
        errors = [
            line[len(prefix) :] for line in result.stderr.splitlines() if line.startswith(prefix)
        ]
        if errors and result.returncode != 2:
            raise SystemExit(f"{arguments}: parser error with exit code {result.returncode}")
        cases.append({"arguments": arguments, "error": errors[-1] if errors else None})
    return cases


# Read-only commands: what setup.py prints and returns for each argument list,
# run like CLI_CASES. Later ports add cases here as their commands land.
# argparse's own parse errors (unknown flags, bad choices) don't belong here:
# the Rust port words those as clap does.
def command_cases() -> list[list[str]]:
    circles = list(setup.profiles(setup.catalog()))
    cases = [["--validate-catalog"], ["--list"], ["--grimoire", "--format", "json"]]
    for circle in circles:
        cases.append(["--list", "--circle", circle])
        cases.append(["--grimoire", "--profile", circle, "--format", "json"])
    cases += [
        ["--list", "--only", "micro,Zellij", "--summon", " glow ", "--skip", "zellij"],
        ["--list", "--circle", "Terminal,ai", "--banish", "micro", "--format", "json"],
        ["--list", "--trust", "omp"],
        ["--list", "--theme-only"],
        ["--list", "--theme-only", "--format", "json"],
        ["--list", "--summon", "mcro"],
        ["--list", "--only", "mcro,granteed,zzzzzzzzzzz"],
        ["--list", "--only", "zzzzzzzzzzz"],
        ["--list", "--circle", "develper,termnal"],
        ["--list", "--banish", "zzzz"],
        ["--list", "--invite", "omp,nope"],
        ["--completion", "bash"],
        ["--completion", "zsh"],
        ["--completion", "zsh", "--only", "not-in-the-grimoire"],
        ["--completion", "bash", "--status"],
    ]
    # Text scrying in an empty home with nothing on PATH: every circle, each
    # install method, the entries with special blockers, and the theme.
    cases += [[], ["--quiet"], ["--theme-only"], ["--theme-only", "--quiet"]]
    cases += [["--circle", circle] for circle in circles]
    cases += [
        ["--apps-only", "--only", "omp"],
        ["--apps-only", "--only", "omp,granted,prettier,posting", "--invite", "omp,posting"],
        ["--apps-only", "--only", "bitwarden,d2,libreoffice,delta,calcurse,llama-cpp-vulkan"],
        ["--apps-only", "--summon", "aws-cdk-cli,prettier,harlequin", "--trust", "aws-cdk-cli"],
        ["--only", "micro", "--quiet"],
        ["--desktop", "--only", "dracula-sakura-wallpaper", "--trust", "dracula-sakura-wallpaper"],
        ["--desktop", "--only", "micro"],
        ["--theme-only", "--replace", ".zshrc", "--replace", "./.config//bat/config"],
        ["--circle", "terminal", "--banish", "micro,zellij", "--quiet"],
    ]
    # Vigils in the same empty machine: text and JSON, every method, the theme.
    cases += [
        ["--vigil"],
        ["--status", "--format", "json"],
        ["--vigil", "--circle", "terminal"],
        ["--vigil", "--apps-only", "--only", "omp,granted,prettier,posting", "--invite", "omp"],
        ["--vigil", "--apps-only", "--only", "bitwarden,d2,aws-cdk-cli", "--format", "json"],
        ["--vigil", "--theme-only", "--format", "json"],
        ["--vigil", "--quiet", "--banish", "micro"],
    ]
    # Scrying an empty home: whole new files, repetitions, and every refusal.
    kitty = ".config/ryoku/user_edits/kitty/kitty.conf"
    cases += [
        ["--theme-only", "--scry", ".zshrc"],
        ["--scry", kitty, "--diff", ".config/btop/btop.conf", "--scry", kitty],
        ["--scry", ".config/hallow/starship.toml"],
        ["--scry", ".config/kitty/kitty.conf"],
        ["--apps-only", "--scry", ".zshrc"],
        ["--scry", "/tmp/elsewhere"],
        ["--scry", ".config/../../elsewhere"],
        ["--scry", "./.zshrc"],
        ["--scry", ".config//hallow/starship.toml"],
        ["--scry", "bad\x1b[31m"],
        ["--scry", "café"],
        ["--scry", ".zshrc", "--scry", "../late"],
        ["--scry", ".zshrc", "--scry", ".not-managed"],
    ]
    return cases


def run_command(arguments: list[str]) -> dict:
    with tempfile.TemporaryDirectory(prefix="hallow-golden-") as temporary:
        home = Path(temporary) / "home"
        empty = Path(temporary) / "bin"
        home.mkdir()
        empty.mkdir()
        result = subprocess.run(
            [sys.executable, "-B", str(ROOT / "setup.py"), *arguments],
            env={"HOME": str(home), "PATH": str(empty)},
            stdin=subprocess.DEVNULL,
            capture_output=True,
            check=False,
            cwd=temporary,
        )
        if any(home.iterdir()):
            raise SystemExit(f"{arguments} wrote to its home directory")
    stderr = result.stderr.decode()
    usage = [line for line in stderr.splitlines() if line.startswith("setup.py: error: ")]
    errors = [line for line in stderr.splitlines() if line.startswith("ERROR: ")]
    if usage:
        failure = {"kind": "usage", "message": usage[-1][len("setup.py: error: ") :]}
    elif errors:
        failure = {"kind": "error", "message": errors[-1][len("ERROR: ") :]}
    else:
        failure = None
    return {
        "arguments": arguments,
        "exit_code": result.returncode,
        "stdout": result.stdout.decode(),
        "failure": failure,
    }


def commands() -> list[dict]:
    return [run_command(arguments) for arguments in command_cases()]


# Flatpak's user repo/config, read the way Setup.flatpak_remotes() reads it: a
# configparser keyfile. Each case is text, raw bytes (hex), or a filler size.
FLATPAK_CONFIGS = {
    "flatpak-default": (
        "[core]\nrepo_version=1\nmode=bare-user-only\nmin-free-space-size=500MB\n\n"
        '[remote "flathub"]\nurl=https://dl.flathub.org/repo/\nxa.title=Flathub\n'
        "gpg-verify=true\ngpg-verify-summary=true\n"
    ),
    "empty": "",
    "no-remotes": "[core]\nmode=bare-user-only\n",
    "several": (
        '[remote "flathub"]\nurl=https://dl.flathub.org/repo/\n'
        '[remote "beta"]\nurl = https://example.invalid/beta \n'
    ),
    "no-url": '[remote "flathub"]\ngpg-verify=true\n',
    "default-url": (
        '[DEFAULT]\nurl=https://example.invalid/\n[remote "a"]\n[remote "b"]\nurl=b\n'
        "[DEFAULT]\nother=1\n"
    ),
    "case-and-colon": '[remote "flathub"]\nURL : https://dl.flathub.org/repo/\nurl2=x=y:z\n',
    "continuation": '[remote "a"]\nurl=first\n  second\n\n  third\n\n\n# comment\nnext=1\n',
    "continuation-trailing-space": '[remote "a"]\nurl=first\n  　\n\n',
    "comments": '# top\n; also\n[remote "a"]\n  # indented comment\nurl=x\n  ; inline? no\n',
    "inline-markers-kept": '[remote "a"]\nurl=x # not a comment ; either\n',
    "crlf": '[remote "a"]\r\nurl=x\r\n',
    "cr-only": '[remote "a"]\rurl=x\r',
    "unicode-space": '　[remote "a"]　\nurl = x \n\x1curl2=y\x1f\n',
    "quirky-names": (
        '[remote "]\nurl=empty\n[remote "a"b"]\nurl=inner\n[remote x"]\nurl=no\n'
        '[[remote "y"]]\nurl=brackets\n'
    ),
    "unclosed-header": '[remote "a"]\nurl=x\n[remote "z"\nurl=y\n',
    "header-with-trailer": '[remote "a"] trailing ] more\nurl=x\n',
    "indented-header-continues": '[remote "a"]\nurl=x\n  [remote "b"]\n',
    "indented-option-after-header": '[remote "a"]\n    url=x\n  other=y\n',
    "bom": '﻿[remote "a"]\nurl=x\n',
    "non-ascii": '[remote "café"]\nurl=https://example.invalid/zoë\n',
    "missing-header": "url=x\n",
    "missing-header-later-line": "\n# c\n  url=x\n",
    "duplicate-section": '[remote "a"]\n[remote "a"]\n',
    "duplicate-option": '[remote "a"]\nurl=1\nURL=2\n',
    "duplicate-default-option": "[DEFAULT]\nurl=1\n[DEFAULT]\nurl=2\n",
    "parse-errors": '[remote "a"]\nnodelim\n=v\nurl=ok\n',
    "parse-error-then-duplicate": "[a]\nbad\n[a]\n",
    "empty-option-then-indented": "[a]\n=v\n  more\n",
    "repr-of-bad-line": '[a]\n\tit\'s "odd" \\ \x7fé\n',
    "line-twelve": "[a]\n" + "\n" * 10 + "bad\n",
    "invalid-start": bytes.fromhex("5b615d0a75726c3dff0a"),
    "invalid-continuation": bytes.fromhex("5b615d0a75726c3de228a10a"),
    "invalid-continuation-pair": bytes.fromhex("5b615d0ae28228"),
    "truncated-one": bytes.fromhex("5b615d0a75726c3de2"),
    "truncated-two": bytes.fromhex("5b615d0a75726c3de282"),
    "overlong": bytes.fromhex("5b615d0ac0af0a"),
    "surrogate": bytes.fromhex("5b615d0aeda0800a"),
    "limit": 64 * 1024,
    "oversized": 64 * 1024 + 1,
}


def flatpak_remotes() -> list[dict]:
    cases = []
    for name, config in FLATPAK_CONFIGS.items():
        if isinstance(config, int):
            data, recorded = b"[a]\n" + b"#" * (config - 4), {"filler": config}
        elif isinstance(config, bytes):
            data, recorded = config, {"bytes": config.hex()}
        else:
            data, recorded = config.encode(), {"config": config}
        with tempfile.TemporaryDirectory(prefix="hallow-golden-") as temporary:
            home = Path(temporary).resolve()
            path = home / ".local/share/flatpak/repo/config"
            path.parent.mkdir(parents=True)
            path.write_bytes(data)
            with patch.dict(setup.os.environ, {"HOME": str(home)}, clear=True):
                app = setup.Setup(SimpleNamespace(replace=[], trust=[]))
            try:
                result = {"remotes": app.flatpak_remotes()}
            except SafetyError as error:
                result = {"error": str(error).replace(str(path), "<config>")}
        cases.append({"name": name, **recorded, **result})
    return cases


# difflib.unified_diff over lines, as --scry calls it: small edits, context
# splitting into several hunks, missing final newlines, and inputs of 200+
# lines where popular lines are left out of matching (autojunk).
def diff_pairs() -> dict[str, tuple[str, str]]:
    numbered = "".join(f"line {index}\n" for index in range(40))
    popular = "".join(("}\n" if index % 3 else f"item {index}\n") for index in range(300))
    return {
        "identical": ("a\nb\n", "a\nb\n"),
        "both-empty": ("", ""),
        "from-empty": ("", "one\ntwo\n"),
        "to-empty": ("one\ntwo\n", ""),
        "one-line": ("old\n", "new\n"),
        "insert-middle": ("a\nb\nc\n", "a\nb\nx\nc\n"),
        "no-final-newline": ("private local setting", "desired\n"),
        "both-unterminated": ("a\nb", "a\nc"),
        "far-apart": (
            numbered,
            numbered.replace("line 2\n", "LINE 2\n").replace("line 30\n", "LINE 30\n"),
        ),
        "close-together": (
            numbered,
            numbered.replace("line 5\n", "x\n").replace("line 11\n", "y\n"),
        ),
        "context-at-edges": (numbered, "first\n" + numbered + "last\n"),
        "popular-lines": (popular, popular.replace("item 150\n", "item 150!\n")),
        "popular-reordered": (popular, popular[len(popular) // 2 :] + popular[: len(popular) // 2]),
        "unicode": ("café\n🕯️ candle\n", "café\n🕯️ candles\nzoë\n"),
    }


def unified_diffs() -> list[dict]:
    return [
        {
            "name": name,
            "current": current,
            "desired": desired,
            "diff": list(
                difflib.unified_diff(
                    current.splitlines(keepends=True),
                    desired.splitlines(keepends=True),
                    fromfile="current/x",
                    tofile="desired/x",
                )
            ),
        }
        for name, (current, desired) in diff_pairs().items()
    ]


# --divine on pinned machines: nothing on PATH (so no probes run), fixed disk
# space, and the architecture and Ryoku check as given. Text and JSON reports.
DOCTOR_MACHINES = {
    "x86_64-not-ryoku": ("x86_64", False),
    "aarch64-ryoku": ("aarch64", True),
}
DISK = {"/": (512 * 1024**3, 300 * 1024**3, 212 * 1024**3)}
HOME_DISK = (1024**4, 2**40 - 2**39, 2**39 + 7)


def doctor() -> list[dict]:
    cases = []
    for name, (architecture, ryoku) in DOCTOR_MACHINES.items():
        with tempfile.TemporaryDirectory(prefix="hallow-golden-") as temporary:
            home = Path(temporary).resolve()

            def usage(path):
                total, used, free = DISK.get(str(path), HOME_DISK)
                return setup.shutil._ntuple_diskusage(total, used, free)

            with (
                patch.dict(setup.os.environ, {"HOME": str(home), "PATH": ""}, clear=True),
                on(architecture),
                patch.object(setup, "ryoku_cachyos", return_value=ryoku),
                patch.object(setup.shutil, "disk_usage", side_effect=usage),
            ):
                app = setup.Setup(SimpleNamespace(replace=[], trust=[]))
                document = app.doctor_document()
                outputs = {}
                for format_name in ("text", "json"):
                    stream = io.StringIO()
                    with contextlib.redirect_stdout(stream):
                        setup.print_report(document, format_name)
                    outputs[format_name] = stream.getvalue()
        cases.append(
            {
                "name": name,
                "architecture": architecture,
                "is_ryoku_cachyos": ryoku,
                "disk": {"root": list(DISK["/"]), "home": list(HOME_DISK)},
                **outputs,
            }
        )
    return cases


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
    "theme-replace": ["--theme-only", "--replace", "./.zshrc", "--replace", ".config//bat/config"],
    "delta-blocked": ["--apps-only", "--only", "delta"],
    "terminal-circle": ["--circle", "terminal", "--banish", "zellij"],
    "desktop": [
        "--desktop",
        "--only",
        "dracula-sakura-wallpaper",
        "--trust",
        "dracula-sakura-wallpaper",
    ],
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
    exit_codes = {}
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
            if result.returncode not in (0, 2) or not plan.exists():
                raise SystemExit(
                    f"Plan {name} failed ({result.returncode}): {result.stderr.decode()}"
                )
            outputs[f"plans/{name}.json"] = plan.read_bytes()
            exit_codes[name] = result.returncode
    outputs["plans.json"] = document(
        {
            name: {
                "arguments": arguments,
                "exit_code": exit_codes[name],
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
        "close-matches.json": document(close_matches()),
        "suggestions.json": document(suggestions()),
        "catalog-errors.json": document(catalog_errors()),
        "cli-errors.json": document(cli_errors()),
        "commands.json": document(commands()),
        "flatpak-remotes.json": document(flatpak_remotes()),
        "doctor.json": document(doctor()),
        "unified-diffs.json": document(unified_diffs()),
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
