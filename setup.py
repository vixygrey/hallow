#!/usr/bin/env python3
"""Hallow: a preview-first rite that consecrates a Ryoku (CachyOS) workstation.

Nothing enters uninvited. Python 3.11+, standard library only.
"""

from __future__ import annotations

import argparse
import configparser
import contextlib
import difflib
import fcntl
import json
import os
from pathlib import Path
import re
import shlex
import shutil
import subprocess
import socket
import sys
import tempfile

sys.dont_write_bytecode = True


import archives
from safe_files import Files, SafetyError, digest, paint, relative_path

ROOT = Path(__file__).resolve().parent
METHODS = {
    "pacman",
    "aur",
    "flatpak",
    "npm",
    "pnpm",
    "uv",
    "archive",
    "font",
    "python-helper",
}
FLATHUB = "https://dl.flathub.org/repo/"
WALLPAPER_ID = "dracula-sakura-wallpaper"
PROFILE_PATH = ROOT / "profiles.json"
DIFF_FILE_LIMIT = 64 * 1024
DIFF_OUTPUT_LIMIT = 256 * 1024

RYOKU_THEME_NAME = "Dracula-Sakura"
RYOKU_THEME_PATH = f".local/share/ryoku/themes/{RYOKU_THEME_NAME}"


def ryoku_theme_roles() -> dict[str, str]:
    palette = json.loads((ROOT / "theme/palette.json").read_text())
    if palette["name"] != RYOKU_THEME_NAME:
        raise SafetyError("Unexpected Ryoku palette name")
    colors = palette["colors"]
    roles = {
        "primary": colors["lilac"],
        "primaryText": colors["bg"],
        "surface": colors["panel"],
        "surfaceText": colors["fg"],
        "surfaceVariant": colors["panel_soft"],
        "surfaceContainer": colors["current"],
        "background": colors["bg"],
        "outline": colors["selection"],
        "tertiary": colors["rose"],
    }
    if any(not re.fullmatch(r"#[0-9a-fA-F]{6}", color) for color in roles.values()):
        raise SafetyError("Invalid Ryoku palette color")
    return roles


def ryogami_call(method: str, params: dict) -> dict:
    runtime = os.environ.get("XDG_RUNTIME_DIR")
    if not runtime:
        raise SafetyError("Fixed Ryoku theme requires an active desktop session (XDG_RUNTIME_DIR)")
    with socket.socket(socket.AF_UNIX) as connection:
        connection.settimeout(15)
        connection.connect(str(Path(runtime) / "ryogami.sock"))
        request = {"id": 1, "method": method, "params": params}
        connection.sendall(json.dumps(request).encode() + b"\n")
        with connection.makefile("rb") as stream:
            response = stream.readline(65537)
    if not response or len(response) > 65536 or not response.endswith(b"\n"):
        raise SafetyError(f"Invalid Ryogami reply to {method}")
    result = json.loads(response)
    if result.get("id") != 1:
        raise SafetyError(f"Mismatched Ryogami reply to {method}")
    if result.get("error"):
        raise SafetyError(f"Ryogami {method}: {result['error'].get('message', result['error'])}")
    if not isinstance(result.get("result"), dict):
        raise SafetyError(f"Invalid Ryogami result for {method}")
    return result["result"]


def ryoku_theme_matches(path: Path, roles: dict[str, str]) -> bool:
    try:
        meta = json.loads(Files.read_bounded(path / "meta.json", 4096))
        scheme = json.loads(Files.read_bounded(path / "scheme.json", 16384))
    except (OSError, SafetyError, ValueError):
        return False
    if meta != {"label": RYOKU_THEME_NAME, "provider": "designer"}:
        return False

    def mix(a: str, b: str, ratio: float) -> str:
        left = bytes.fromhex(a[1:])
        right = bytes.fromhex(b[1:])
        return "#" + "".join(f"{int(x + (y - x) * ratio):02x}" for x, y in zip(left, right))

    def ink(color: str) -> str:
        red, green, blue = bytes.fromhex(color[1:])
        return "#000000" if (0.299 * red + 0.587 * green + 0.114 * blue) / 255 > 0.5 else "#ffffff"

    expected = {
        "mPrimary": roles["primary"],
        "mOnPrimary": roles["primaryText"],
        "mSecondary": roles["tertiary"],
        "mOnSecondary": ink(roles["tertiary"]),
        "mTertiary": roles["tertiary"],
        "mOnTertiary": ink(roles["tertiary"]),
        "mSurface": roles["surface"],
        "mOnSurface": roles["surfaceText"],
        "mSurfaceVariant": roles["surfaceVariant"],
        "mOnSurfaceVariant": mix(roles["surfaceText"], roles["surface"], 0.25),
        "mOutline": roles["outline"],
        "mShadow": "#000000",
    }
    return scheme == {
        "dark": {**expected, "mError": "#ffb4ab", "mOnError": "#690005"},
        "light": {**expected, "mError": "#ba1a1a", "mOnError": "#ffffff"},
    }


# Ryoku materializes its own Kitty and Yazi files on updates, so fork those
# through its user_edits overlay. Ryoku doctor can remove Starship and Fastfetch
# overlay forks that conflict with live user configs; managed Zsh loads our
# copies directly from the separate hallow directory instead.
RYOKU_OWNED_CONFIG = {"kitty", "yazi"}
SHELL_CONFIG = {"fastfetch", "starship.toml"}


def theme_destination(relative: str) -> str:
    parts = Path(relative).parts
    if len(parts) >= 2 and parts[0] == ".config":
        if parts[1] in RYOKU_OWNED_CONFIG:
            return str(Path(".config/ryoku/user_edits", *parts[1:]))
        if parts[1] in SHELL_CONFIG:
            return str(Path(".config/hallow", *parts[1:]))
    return relative


def dotfile_sources():
    if (ROOT / "dotfiles").is_symlink():
        raise SafetyError("Repository dotfiles directory must not be a symlink")
    for source in sorted((ROOT / "dotfiles").rglob("*")):
        if source.is_symlink():
            raise SafetyError(f"Repository dotfile must not be a symlink: {str(source)!r}")
        if source.is_file():
            relative = str(source.relative_to(ROOT / "dotfiles"))
            yield theme_destination(relative), source


def command_files(entry: dict):
    if entry["id"] == "helix":
        yield ".local/bin/hx", b'#!/bin/sh\nexec /usr/bin/helix "$@"\n', 0o755


def diff_text(data: bytes, name: str) -> str:
    try:
        text = data.decode("utf-8")
    except UnicodeDecodeError:
        raise SafetyError(f"Unsuitable non-UTF-8 content: {name}") from None
    if any(character != "\n" and not character.isprintable() for character in text):
        raise SafetyError(f"Unsuitable binary or control-character content: {name}")
    return text


def safe_diff_name(name: str) -> str:
    if any(not 32 <= ord(character) <= 126 for character in name):
        raise SafetyError("Unsafe --diff path (non-printable or non-ASCII character)")
    path = relative_path(name)
    if str(path) != name:
        raise SafetyError("Unsafe --diff path (use an exact home-relative path)")
    return name


def profiles(entries: list[dict]) -> dict[str, list[str]]:
    try:
        values = json.loads(PROFILE_PATH.read_text())
    except (json.JSONDecodeError, OSError) as error:
        raise SafetyError(f"Cannot read profiles: {error}") from None
    if not isinstance(values, dict) or not values:
        raise SafetyError("Profiles must be a non-empty object")
    identifiers = {entry["id"] for entry in entries}
    aliases = {
        name.lower().strip(): entry["id"]
        for entry in entries
        for name in [entry["id"], entry["name"], *entry.get("aliases", [])]
    }
    for name, members in values.items():
        if not isinstance(name, str) or not re.fullmatch(r"[a-z0-9][a-z0-9-]*", name):
            raise SafetyError(f"Invalid profile name: {name!r}")
        if (
            not isinstance(members, list)
            or not members
            or not all(isinstance(identifier, str) for identifier in members)
            or len(members) != len(set(members))
        ):
            raise SafetyError(f"{name}: profile members must be a unique non-empty list")
        for identifier in members:
            if identifier not in identifiers:
                if aliases.get(identifier.lower().strip()):
                    raise SafetyError(
                        f"{name}: profile members must use canonical IDs: {identifier}"
                    )
                raise SafetyError(f"{name}: unknown profile member: {identifier}")
    return values


def profile_memberships(profile_map: dict[str, list[str]]) -> dict[str, list[str]]:
    memberships = {}
    for name, members in profile_map.items():
        for identifier in members:
            memberships.setdefault(identifier, []).append(name)
    return memberships


def selected_profile_ids(profile_map: dict[str, list[str]], names: list[str]) -> set[str]:
    return {identifier for name in names for identifier in profile_map[name]}


def catalog_paths() -> list[Path]:
    return [*sorted((ROOT / "catalog").glob("*.json")), PROFILE_PATH]


def catalog() -> list[dict]:
    entries = []
    for path in sorted((ROOT / "catalog").glob("*.json")):
        entries.extend(json.loads(path.read_text()))
    validate_catalog(entries)
    profiles(entries)
    seen = set()
    for entry in entries:
        identifier = entry["id"]
        if not re.fullmatch(r"[a-z0-9][a-z0-9-]*", identifier) or identifier in seen:
            raise SafetyError(f"Duplicate or invalid catalog ID: {identifier}")
        seen.add(identifier)
        if entry["method"] not in METHODS or not entry["source"].startswith("https://"):
            raise SafetyError(f"Invalid catalog source or method: {identifier}")
        package = entry["package"]
        if not package or package.startswith("-") or any(c.isspace() for c in package):
            raise SafetyError(f"Invalid package: {identifier}")
        if entry["method"] in {"npm", "pnpm", "uv", "archive", "font", "python-helper"}:
            if not re.fullmatch(r"[A-Za-z0-9][A-Za-z0-9.+_-]*", entry.get("version", "")):
                raise SafetyError(f"An exact version is required: {identifier}")
        if entry["method"] in {"archive", "font"} or "artifacts" in entry:
            artifacts = [entry] if entry["method"] == "font" else entry["artifacts"].values()
            for artifact in artifacts:
                if not artifact["url"].startswith("https://") or not re.fullmatch(
                    r"[0-9a-f]{64}", artifact["sha256"]
                ):
                    raise SafetyError(f"Invalid pinned artifact: {identifier}")
                if artifact.get("format", "tar") not in {"tar", "deb", "raw"}:
                    raise SafetyError(f"Unsupported artifact format: {identifier}")
                if artifact.get("format") == "raw":
                    relative_path(artifact["filename"])
            command_sets = [
                entry.get("commands", {}),
                *(artifact.get("commands", {}) for artifact in artifacts),
            ]
            for commands in command_sets:
                for command, member in commands.items():
                    if not re.fullmatch(r"[a-zA-Z0-9][a-zA-Z0-9._-]*", command):
                        raise SafetyError(f"Invalid command: {command}")
                    relative_path(member)
    if not entries:
        raise SafetyError("Application catalog is empty")
    return entries


def validate_catalog(entries: list[dict]) -> None:
    aliases = {}
    commands = {architecture: set() for architecture in ("x86_64", "aarch64")}
    required = {"id", "name", "method", "package", "source", "notes", "third_party"}
    versioned = {"npm", "pnpm", "uv", "archive", "font", "python-helper"}
    for entry in entries:
        identifier = entry.get("id", "")
        missing = required - entry.keys()
        if missing or not isinstance(entry.get("third_party"), bool):
            raise SafetyError(f"{identifier}: missing required catalog fields")
        if not entry["source"].startswith("https://"):
            raise SafetyError(f"{identifier}: source must use HTTPS")
        if entry["method"] not in METHODS:
            raise SafetyError(f"{identifier}: unsupported method")
        if entry["method"] in versioned and not re.fullmatch(
            r"[A-Za-z0-9][A-Za-z0-9.+_-]*", entry.get("version", "")
        ):
            raise SafetyError(f"{identifier}: exact version required")
        for name in [identifier, entry["name"], *entry.get("aliases", [])]:
            key = name.lower().strip()
            if not key or (key in aliases and aliases[key] != identifier):
                raise SafetyError(f"{identifier}: duplicate ID or alias: {name}")
            aliases[key] = identifier
        if entry["method"] == "archive":
            artifacts = entry.get("artifacts", {})
            if set(artifacts) != {"x86_64", "aarch64"}:
                raise SafetyError(f"{identifier}: archive requires x86_64 and aarch64 artifacts")
        for architecture, artifact in entry.get("artifacts", {}).items():
            if architecture not in commands:
                raise SafetyError(f"{identifier}: unsupported artifact architecture")
            if not artifact.get("url", "").startswith("https://") or not re.fullmatch(
                r"[0-9a-f]{64}", artifact.get("sha256", "")
            ):
                raise SafetyError(f"{identifier}: invalid pinned artifact")
            for command, member in artifact.get("commands", entry.get("commands", {})).items():
                if command in commands[architecture]:
                    raise SafetyError(f"{identifier}: duplicate command: {command}")
                commands[architecture].add(command)
                relative_path(member)
        for formula in entry.get("runtime_libs", []):
            if entry["method"] not in {"archive", "pacman", "aur"} or not re.fullmatch(
                r"[a-z0-9][a-z0-9@+._-]*", formula
            ):
                raise SafetyError(f"{identifier}: invalid runtime_libs entry")


def ryoku_cachyos() -> bool:
    if sys.platform != "linux":
        return False
    release = {}
    for line in Path("/etc/os-release").read_text().splitlines():
        if "=" in line and not line.startswith("#"):
            key, value = line.split("=", 1)
            release[key] = value.strip("\"'")
    if release.get("ID", "").lower() != "cachyos":
        return False
    return Path("/usr/bin/ryoku").is_file()


def tokens(values) -> set[str]:
    return {token.strip() for value in values for token in value.split(",") if token.strip()}


def suggest(unknown: set[str], candidates: dict[str, str]) -> str:
    hints = []
    for name in sorted(unknown):
        match = difflib.get_close_matches(name, candidates.keys(), n=1, cutoff=0.6)
        if match:
            hints.append(f"{candidates[match[0]]} (not {name!r})")
    return "; ".join(hints)


PLAN_SCHEMA_VERSION = 4


def catalog_digest() -> str:
    chunks = []
    for path in catalog_paths():
        name = str(path.relative_to(ROOT)).encode()
        data = path.read_bytes()
        chunks.extend([len(name).to_bytes(8), name, len(data).to_bytes(8), data])
    return digest(b"".join(chunks))


def intent(args) -> dict:
    return {
        "apps_only": args.apps_only,
        "desktop": args.desktop,
        "fixed_theme": args.fixed_theme,
        "only": sorted(set(args.only)),
        "profiles": sorted(set(args.profile)),
        "replace": sorted({str(relative_path(value)) for value in args.replace}),
        "skip": sorted(set(args.skip)),
        "theme_only": args.theme_only,
        "trust": sorted(set(args.trust)),
    }


def select(entries: list[dict], value: dict, profile_ids: set[str]) -> list[dict]:
    if value["theme_only"]:
        return []
    requested = set(value["only"]) | profile_ids
    return [
        entry
        for entry in entries
        if (not requested or entry["id"] in requested) and entry["id"] not in value["skip"]
    ]


def action_records(setup) -> list[dict]:
    records = []
    for kind, payload in setup.steps:
        if kind in {"app", "font-cache", "receipt-migrate"}:
            records.append(
                {
                    "id": payload["id"],
                    "kind": kind,
                    "method": payload["method"],
                    "package": payload["package"],
                    "source": payload["source"],
                    "version": payload.get("version", ""),
                }
            )
            if payload["method"] == "font":
                records[-1]["font_readiness"] = setup.font_details(payload) | {
                    "payload_preflight_required": kind == "app"
                }
        elif kind == "file":
            name, data, mode = payload
            records.append({"digest": digest(data), "kind": kind, "mode": mode, "path": name})
        else:
            records.append({"kind": kind, "value": payload})
    return records


def plan_document(setup, value: dict) -> dict:
    return {
        "actions": action_records(setup),
        "blockers": setup.blocks,
        "catalog_digest": catalog_digest(),
        "intent": value,
        "preflight": {
            "architecture": archives.machine_arch(),
            "is_ryoku_cachyos": ryoku_cachyos(),
            "platform": sys.platform,
        },
        "preserved_conflicts": setup.preserved,
        "schema_version": PLAN_SCHEMA_VERSION,
        "selected_ids": sorted(entry["id"] for entry in setup.selected),
    }


def plan_bytes(document: dict) -> bytes:
    return (json.dumps(document, indent=2, sort_keys=True) + "\n").encode()


def print_report(document: dict, format_name: str):
    if format_name == "json":
        print(json.dumps(document, indent=2, sort_keys=True))
        return
    if document["kind"] == "status":
        for entry in document["apps"]:
            print(f"APP {paint(entry['state'].upper())} {entry['id']} [{entry['method']}]")
            for record in entry.get("font_files", []):
                print(f"FONT {paint(record['state'].upper())} {record['path']}")
            for record in entry.get("retired_fonts", []):
                print(f"RETAINED FONT {paint(record['state'].upper())} {record['path']}")
            if entry.get("cache_pending") and not entry["cache_available"]:
                print("FONT CACHE fc-cache unavailable; cache remains pending")
        for entry in document["files"]:
            print(f"FILE {paint(entry['state'].upper())} {entry['path']}")
        return
    for check in document["checks"]:
        print(f"CHECK {paint(check['state'].upper())} {check['id']}: {check['remediation']}")


def write_plan(path: str, data: bytes):
    target = Path(path)
    if not target.parent.is_dir() or target.is_symlink() or target.exists():
        raise SafetyError(
            f"Plan output must be a new regular file in an existing directory: {target}"
        )
    fd = os.open(target, os.O_WRONLY | os.O_CREAT | os.O_EXCL | os.O_NOFOLLOW, 0o600)
    with os.fdopen(fd, "wb") as stream:
        stream.write(data)
        stream.flush()
        os.fsync(stream.fileno())


def load_plan(path: str) -> dict:
    try:
        document = json.loads(Files.read(Path(path)))
    except (json.JSONDecodeError, OSError) as error:
        raise SafetyError(f"Cannot read plan: {error}") from None
    required = {
        "actions",
        "blockers",
        "catalog_digest",
        "intent",
        "preflight",
        "preserved_conflicts",
        "schema_version",
        "selected_ids",
    }
    if not isinstance(document, dict) or set(document) != required:
        raise SafetyError("Invalid plan schema")
    value = document["intent"]
    fields = {
        "apps_only",
        "fixed_theme",
        "desktop",
        "only",
        "profiles",
        "replace",
        "skip",
        "theme_only",
        "trust",
    }
    if (
        document["schema_version"] != PLAN_SCHEMA_VERSION
        or not isinstance(value, dict)
        or set(value) != fields
    ):
        raise SafetyError("Unsupported plan schema")
    if not re.fullmatch(r"[0-9a-f]{64}", document["catalog_digest"]):
        raise SafetyError("Invalid plan catalog digest")
    for name in fields:
        expected = (
            isinstance(value[name], bool)
            if name in {"apps_only", "desktop", "fixed_theme", "theme_only"}
            else isinstance(value[name], list)
            and value[name] == sorted(set(value[name]))
            and all(isinstance(item, str) for item in value[name])
        )
        if not expected:
            raise SafetyError(f"Invalid plan intent: {name}")
    if document["selected_ids"] != sorted(set(document["selected_ids"])) or not all(
        isinstance(item, str) for item in document["selected_ids"]
    ):
        raise SafetyError("Invalid plan selected IDs")
    return document


class Setup:
    def __init__(self, args):
        self.args = args
        self.files = Files(Path.home(), args.replace)
        self.env = os.environ.copy()
        home = str(self.files.home)
        paths = [
            f"{home}/.local/bin",
            f"{home}/.local/share/hallow/npm/bin",
            f"{home}/.local/share/hallow/pnpm/bin",
        ]
        self.env["PATH"] = os.pathsep.join(paths + [self.env.get("PATH", "")])
        self.env.update(
            UV_TOOL_BIN_DIR=f"{home}/.local/bin",
            PNPM_HOME=f"{home}/.local/share/hallow/pnpm",
            npm_config_update_notifier="false",
        )
        self.steps: list[tuple[str, object]] = []
        self.blocks: list[str] = []
        self.preserved: list[str] = []
        self.dependencies = set()
        self.trust = tokens(args.trust)
        self.pacman_packages = None
        self.manager_packages = {}
        self.selected: list[dict] = []

    def executable(self, name: str) -> str | None:
        return shutil.which(name, path=self.env["PATH"])

    def run(self, argv: list[str], capture=False, env: dict[str, str] | None = None):
        executable = self.executable(argv[0])
        if not executable:
            raise SafetyError(f"Required executable is missing: {argv[0]}")
        return subprocess.run(
            [executable, *argv[1:]],
            env=self.env if env is None else env,
            check=False,
            text=True,
            capture_output=capture,
        )

    def command(self, argv: list[str]):
        print("+ " + shlex.join(argv), flush=True)
        result = self.run(argv)
        if result.returncode:
            raise SafetyError(
                f"Command failed with exit {result.returncode}; stopped without marking it installed"
            )

    def configure_delta_pager(self) -> None:
        # Delta is useless until git is told to use it; wire the two settings its own docs
        # call the minimal setup, but never override a pager/diffFilter you already chose.
        for key, value in (
            ("core.pager", "delta"),
            ("interactive.diffFilter", "delta --color-only"),
        ):
            current = self.run(["git", "config", "--global", "--get", key], capture=True)
            existing = current.stdout.strip() if current.returncode == 0 else ""
            if existing and existing != value:
                continue
            if existing != value:
                self.command(["git", "config", "--global", key, value])

    def pacman_installed(self) -> set[str]:
        if self.pacman_packages is None:
            self.pacman_packages = set()
            if self.executable("pacman"):
                result = self.run(["pacman", "-Qq"], capture=True)
                if result.returncode:
                    raise SafetyError("Cannot read installed pacman packages")
                self.pacman_packages = set(result.stdout.splitlines())
        return self.pacman_packages

    def dependency(self, formula: str):
        if not re.fullmatch(r"[a-z0-9][a-z0-9@+._-]*", formula):
            raise SafetyError(f"Implicit prerequisites must be pacman package names: {formula}")
        if formula in self.dependencies or formula in self.pacman_installed():
            return
        self.dependencies.add(formula)
        if not self.executable("pacman"):
            self.blocks.append(
                f"pacman required for {formula}; apply requires a Ryoku CachyOS host"
            )
        else:
            self.steps.append(("dependency", formula))

    def manager(self, name: str, formula: str):
        if not self.executable(name):
            self.dependency(formula)

    def pnpm_version(self, package: str) -> str | None:
        if not self.executable("pnpm"):
            return None
        if "pnpm" not in self.manager_packages:
            result = self.run(["pnpm", "list", "--global", "--depth", "0", "--json"], capture=True)
            if result.returncode:
                raise SafetyError("Cannot inspect pnpm global installations")
            try:
                packages = json.loads(result.stdout)
            except json.JSONDecodeError:
                raise SafetyError("Cannot parse pnpm global installations") from None
            if not isinstance(packages, list):
                raise SafetyError("Unexpected pnpm global installation report")
            self.manager_packages["pnpm"] = packages
        for item in self.manager_packages["pnpm"]:
            if isinstance(item, dict) and isinstance(item.get("dependencies"), dict):
                found = item["dependencies"].get(package)
                if isinstance(found, dict) and isinstance(found.get("version"), str):
                    return found["version"]
        return None

    def flatpak_data(self) -> Path:
        return Path(self.env.get("XDG_DATA_HOME") or self.files.home / ".local/share") / "flatpak"

    def flatpak_remotes(self) -> dict[str, str]:
        config = self.flatpak_data() / "repo/config"
        if not config.exists():
            return {}
        try:
            parser = configparser.ConfigParser(interpolation=None)
            parser.read_string(Files.read_bounded(config, DIFF_FILE_LIMIT).decode("utf-8"))
            return {
                section[len('remote "') : -1]: parser.get(section, "url", fallback="")
                for section in parser.sections()
                if section.startswith('remote "') and section.endswith('"')
            }
        except (OSError, UnicodeError, ValueError, configparser.Error, SafetyError) as error:
            raise SafetyError(f"Cannot inspect user Flatpak remotes: {error}") from None

    def is_installed(self, entry: dict) -> bool:
        method, package = entry["method"], entry["package"]
        if method == "python-helper":
            return self.helper_installed(entry)
        if method in {"pacman", "aur"}:
            installed_packages = self.pacman_installed()
            if package not in installed_packages:
                return False
            if any(formula not in installed_packages for formula in entry.get("runtime_libs", [])):
                return False
            if entry["id"] == "llama-cpp-vulkan":
                # Package presence alone doesn't prove the GPU backend works; pacman has no
                # receipt to invalidate the way archive installs do, so track verification
                # with our own marker, written only after a passing install_app() smoke check.
                return self.files.target(".local/state/hallow/vulkan-verified").is_file()
            return True
        if method == "flatpak":
            if not self.executable("flatpak"):
                return False
            return any(
                (root / "app" / package / "current/active/metadata").is_file()
                for root in (self.flatpak_data(), Path("/var/lib/flatpak"))
            )
        if method in {"archive", "font"}:
            return archives.installed(entry, self.files)
        if method == "npm":
            metadata = self.files.target(
                f".local/share/hallow/npm/lib/node_modules/{package}/package.json"
            )
            if metadata.is_file():
                return json.loads(self.files.read(metadata)).get("version") == entry["version"]
            return False
        if method == "pnpm":
            try:
                command = self.files.target(".local/share/hallow/pnpm/bin/prettier")
            except SafetyError:
                return False
            return (
                command.is_file()
                and os.access(command, os.X_OK)
                and self.pnpm_version(package) == entry["version"]
            )
        if method == "uv" and self.executable("uv"):
            if method not in self.manager_packages:
                result = self.run(["uv", "tool", "list"], capture=True)
                if result.returncode:
                    raise SafetyError("Cannot inspect uv tool installations")
                self.manager_packages[method] = result.stdout.splitlines()
            base = package.split("[")[0].lower().replace("_", "-")
            return f"{base} v{entry['version']}" in self.manager_packages[method]
        return False

    def helper_paths(self, entry: dict):
        relative = f".local/share/hallow/venvs/{entry['id']}"
        base = self.files.target(relative)
        marker = self.files.target(relative + "/.hallow-owned")
        command = f".local/bin/{entry['id']}"
        wrapper = ("#!/bin/sh\nexec " + shlex.quote(str(base / "bin/python")) + ' "$@"\n').encode()
        return relative, base, marker, command, wrapper

    def helper_installed(self, entry: dict) -> bool:
        relative, base, marker, command, wrapper = self.helper_paths(entry)
        if not marker.is_file() or self.files.read(marker) != entry["id"].encode():
            return False
        if (
            not (base / "bin/python").is_file()
            or self.files.status(command, wrapper, 0o755) != "unchanged"
        ):
            return False
        result = subprocess.run(
            [
                str(base / "bin/python"),
                "-c",
                'import importlib.metadata; print(importlib.metadata.version("PyYAML"))',
            ],
            text=True,
            capture_output=True,
            env=self.env,
            check=False,
        )
        return result.returncode == 0 and result.stdout.strip() == entry["version"]

    def font_details(self, entry: dict) -> dict:
        receipt = archives.font_receipt(entry, self.files)
        details = {
            "cache_pending": receipt.get("cache_pending", False),
            "cache_available": bool(self.executable("fc-cache")),
        }
        for field, output in (("files", "font_files"), ("retired", "retired_fonts")):
            records = []
            for name, record in sorted(receipt.get(field, {}).items()):
                try:
                    path = self.files.target(name)
                    if not path.exists():
                        state = "missing"
                    elif not path.is_file():
                        state = "protected"
                    else:
                        state = (
                            "unchanged"
                            if digest(self.files.read(path)) == record["sha256"]
                            else "modified"
                        )
                except SafetyError:
                    state = "protected"
                records.append({"path": name, "state": state})
            details[output] = records
        return details

    def cache_font(self, entry: dict):
        receipt = archives.font_receipt(entry, self.files)
        if not receipt.get("cache_pending", False):
            return
        if not self.executable("fc-cache"):
            raise SafetyError(
                f"{entry['id']}: fc-cache unavailable; font payload installed, cache remains pending"
            )
        try:
            self.command(["fc-cache", "-f", str(self.files.home / archives.FONT_DIRECTORY)])
        except (SafetyError, OSError, subprocess.SubprocessError) as error:
            raise SafetyError(
                f"{entry['id']}: font cache remains pending; rerun to retry without downloading: "
                f"{error}"
            ) from error
        receipt["cache_pending"] = False
        archives.save_font_receipt(entry, self.files, receipt)

    def wallpaper_path(self, entry: dict) -> Path:
        artifact = archives.artifact_for(entry)
        base = f".local/share/hallow/apps/{entry['id']}/{entry['version']}"
        return self.files.target(f"{base}/{artifact['filename']}")

    def app_status(self, entry: dict) -> dict:
        identifier, method = entry["id"], entry["method"]
        if identifier == "helix":
            for name, data, mode in command_files(entry):
                state = self.files.status(name, data, mode)
                if state in {"preserve", "protected"}:
                    return {"id": identifier, "method": method, "state": "command-conflict"}
                if state != "unchanged":
                    return {"id": identifier, "method": method, "state": "missing"}
        if method in {"archive", "font"}:
            try:
                if self.is_installed(entry):
                    if method == "font":
                        details = self.font_details(entry)
                        return {
                            "id": identifier,
                            "method": method,
                            "state": "cache-pending" if details["cache_pending"] else "installed",
                            **details,
                        }
                    return {"id": identifier, "method": method, "state": "installed"}
            except (OSError, ValueError, SafetyError, subprocess.SubprocessError):
                pass
            try:
                if self.files.target(archives.receipt_path(entry)).exists():
                    return {
                        "id": identifier,
                        "method": method,
                        "state": "stale-receipt",
                        **(self.font_details(entry) if method == "font" else {}),
                    }
            except SafetyError:
                return {"id": identifier, "method": method, "state": "stale-receipt"}
        else:
            try:
                if self.is_installed(entry):
                    return {"id": identifier, "method": method, "state": "installed"}
            except (OSError, ValueError, SafetyError, subprocess.SubprocessError):
                return {"id": identifier, "method": method, "state": "blocked"}
        paths = {name: data for name, data, _ in command_files(entry)}
        if method == "archive":
            paths.update(archives.wrappers(entry, self.files.home))
        if method == "python-helper":
            _, _, _, name, wrapper = self.helper_paths(entry)
            paths[name] = wrapper
        for name, data in paths.items():
            if self.files.status(name, data, 0o755) in {"preserve", "protected"}:
                return {"id": identifier, "method": method, "state": "command-conflict"}
        if method == "pnpm":
            try:
                command = self.files.target(".local/share/hallow/pnpm/bin/prettier")
                if command.exists() and (
                    not command.is_file() or self.pnpm_version(entry["package"]) is None
                ):
                    return {"id": identifier, "method": method, "state": "command-conflict"}
            except SafetyError:
                return {"id": identifier, "method": method, "state": "command-conflict"}
        if entry.get("third_party") and identifier not in self.trust:
            return {"id": identifier, "method": method, "state": "blocked"}
        managers = {
            "pacman": "pacman",
            "aur": "yay",
            "flatpak": "flatpak",
            "npm": "npm",
            "pnpm": "pacman",
            "uv": "uv",
            "python-helper": "uv",
        }
        if method in managers and not self.executable(managers[method]):
            return {"id": identifier, "method": method, "state": "blocked"}
        return {"id": identifier, "method": method, "state": "missing"}

    def file_status(self) -> list[dict]:
        records = {}
        for entry in self.selected:
            for name, data, mode in command_files(entry):
                records[name] = (data, mode)
        if not self.args.apps_only:
            for name, source in dotfile_sources():
                records[name] = (source.read_bytes(), 0o600)
        states = {
            "create": "missing",
            "mode": "unchanged",
            "preserve": "preserved",
            "protected": "protected",
            "replace": "preserved",
            "unchanged": "unchanged",
        }
        return [
            {"path": name, "state": states[self.files.status(name, data, mode)]}
            for name, (data, mode) in records.items()
        ]

    def status_document(self) -> dict:
        return {
            "apps": [self.app_status(entry) for entry in self.selected],
            "files": self.file_status(),
            "kind": "status",
        }

    def doctor_document(self) -> dict:
        checks = []

        def check(identifier: str, state: str, remediation: str, **values):
            checks.append({"id": identifier, "remediation": remediation, "state": state, **values})

        check(
            "ryoku_cachyos",
            "ready" if ryoku_cachyos() else "blocked",
            "Run --apply only from Ryoku (CachyOS edition) as a non-root user.",
        )
        architecture = archives.machine_arch()
        check(
            "architecture",
            "ready" if architecture == "x86_64" else "blocked",
            "Use a supported x86_64 machine; Ryoku 1.0 ships x86_64 only.",
            value=architecture,
        )
        for command, remediation in (
            ("pacman", "pacman is required and ships with every Arch/CachyOS base install."),
            (
                "yay",
                "yay is required for AUR entries; Ryoku's CachyOS edition ships it by default.",
            ),
            ("flatpak", "flatpak ships by default on Ryoku; reinstall it if missing."),
        ):
            check(command, "ready" if self.executable(command) else "blocked", remediation)
        check(
            "theme",
            "ready" if self.executable("ryogami") else "blocked",
            "Use an active Ryoku desktop session with ryogami (the wallpaper daemon) available.",
        )
        llama = self.executable("llama-cli")
        if llama:
            with tempfile.TemporaryDirectory(prefix="hallow-llama-probe-") as cache:
                result = self.run(
                    ["llama-cli", "--list-devices"],
                    capture=True,
                    env={**self.env, "XDG_CACHE_HOME": cache},
                )
            vulkan = result.returncode == 0 and bool(
                re.search(r"(?m)^\s*Vulkan\d+\s*:", result.stdout)
            )
            check(
                "vulkan",
                "ready" if vulkan else "blocked",
                "Install the Vulkan llama.cpp selection and confirm a working Ryoku/CachyOS GPU driver.",
            )
        else:
            check(
                "vulkan",
                "missing",
                "Install the Vulkan llama.cpp selection and confirm a working Ryoku/CachyOS GPU driver.",
            )
        for identifier, path in (("root-space", Path("/")), ("home-space", self.files.home)):
            usage = shutil.disk_usage(path)
            check(
                identifier,
                "ready",
                "Keep sufficient free space for selected apps, models, and configuration backups.",
                available_bytes=usage.free,
                total_bytes=usage.total,
            )
        return {"checks": checks, "kind": "doctor"}

    def plan_app(self, entry: dict):
        identifier, method, package = entry["id"], entry["method"], entry["package"]
        if identifier == "helix":
            for name, data, mode in command_files(entry):
                if self.files.status(name, data, mode) in {"preserve", "protected"}:
                    self.blocks.append(
                        f"helix: {name} conflicts; explicitly --replace it or skip helix"
                    )
        if identifier == "d2":
            installed = self.pacman_installed()
            if "d2-bin" in installed and "d2" not in installed:
                self.blocks.append(
                    "d2: existing d2-bin may conflict with pacman d2; review and remove it manually before applying"
                )
        if identifier == "libreoffice":
            for name in ("libreoffice", "soffice"):
                relative = f".local/bin/{name}"
                try:
                    command = self.files.target(relative)
                    if command.exists() or command.is_symlink():
                        self.blocks.append(
                            f"libreoffice: {relative} shadows the pacman command; review it manually before applying"
                        )
                except SafetyError as error:
                    self.blocks.append(f"libreoffice: {error}")
        if identifier == "delta":
            self.steps.append(("git-delta-config", None))
        if method in {"archive", "font"}:
            archives.artifact_for(entry)
        details = self.font_details(entry) if method == "font" else {}
        if method == "font":
            for record in details["font_files"]:
                if record["state"] != "unchanged":
                    print(f"FONT {identifier}: {record['path']} {paint(record['state'].upper())}")
            for record in details["retired_fonts"]:
                print(f"RETAINED FONT {record['path']} {paint(record['state'].upper())}")
        if self.is_installed(entry):
            if method in {"archive", "font"} and archives.needs_receipt_migration(
                entry, self.files
            ):
                self.steps.append(("receipt-migrate", entry))
            if method == "font" and details["cache_pending"]:
                print(f"FONT {identifier}: cache pending; retry without downloading")
                self.steps.append(("font-cache", entry))
                return
            if not self.args.quiet:
                print(f"{paint('INSTALLED')} {identifier}")
            return
        if method == "pacman" and package in self.dependencies:
            print(f"{paint('PLANNED')} {identifier} as a prerequisite")
            return
        if entry.get("third_party", False) and identifier not in self.trust:
            self.blocks.append(
                f"{identifier}: review {entry['source']} and explicitly --trust {identifier}"
            )
        if method == "font":
            print(
                f"FONT {identifier}: offline preview is incomplete; downloaded payload will be "
                "validated and all destinations checked before font deployment"
            )
            try:
                destination = self.files.target(archives.FONT_DIRECTORY)
                if destination.exists() and not destination.is_dir():
                    raise SafetyError(f"Not a directory: {destination}")
            except SafetyError as error:
                self.blocks.append(f"{identifier}: {error}")
        if method == "pacman" and not self.executable("pacman"):
            self.blocks.append(
                f"{identifier}: pacman is unavailable in preview; apply requires a Ryoku CachyOS host"
            )
        if method == "aur" and not self.executable("yay"):
            self.blocks.append(
                f"{identifier}: yay is unavailable in preview; apply requires a Ryoku CachyOS host"
            )
        if method == "flatpak":
            if not self.executable("flatpak"):
                self.blocks.append(f"{identifier}: Flatpak is missing")
            else:
                try:
                    remotes = self.flatpak_remotes()
                except SafetyError as error:
                    self.blocks.append(str(error))
                else:
                    if "flathub" not in remotes:
                        if "flathub" not in self.dependencies:
                            self.steps.append(("flathub", None))
                            self.dependencies.add("flathub")
                    elif remotes["flathub"].rstrip("/") != FLATHUB.rstrip("/"):
                        self.blocks.append(
                            "User flathub remote has an unexpected URL; refusing to use or replace it"
                        )
        if method == "npm":
            self.manager("npm", "npm")
        if method == "pnpm":
            self.dependency("pnpm")
            if "pnpm" in self.pacman_installed() and not self.executable("pnpm"):
                self.blocks.append(f"{identifier}: installed pnpm executable is unavailable")
            try:
                command = self.files.target(".local/share/hallow/pnpm/bin/prettier")
                if command.exists() and (
                    not command.is_file() or self.pnpm_version(package) is None
                ):
                    self.blocks.append(
                        f"{identifier}: unmanaged pnpm command path conflicts: {command}"
                    )
            except SafetyError as error:
                self.blocks.append(f"{identifier}: {error}")
        if method in {"uv", "python-helper"}:
            self.manager("uv", "uv")
        if method in {"archive", "pacman", "aur"}:
            for formula in entry.get("runtime_libs", []):
                self.dependency(formula)
        if method == "python-helper":
            relative, base, marker, command, wrapper = self.helper_paths(entry)
            if base.exists() and (
                not marker.is_file() or self.files.read(marker) != identifier.encode()
            ):
                self.blocks.append(
                    f"{identifier}: existing unmanaged virtual environment at {base}; refusing to replace it"
                )
            if self.files.status(command, wrapper) in {"preserve", "protected"}:
                self.blocks.append(
                    f"{identifier}: {command} conflicts; explicitly --replace it or skip the helper"
                )
        if method == "archive":
            for name, data in archives.wrappers(entry, self.files.home).items():
                if self.files.status(name, data) in {"preserve", "protected"}:
                    self.blocks.append(
                        f"{identifier}: command path {name} conflicts; explicitly --replace it or skip the app"
                    )
        if method == "pacman":
            self.dependencies.add(package)
        self.steps.append(("app", entry))

    def plan_file(self, name: str, data: bytes, mode: int = 0o600):
        status = self.files.status(name, data, mode)
        if not (self.args.quiet and status == "unchanged"):
            print(f"{paint(status.upper())} {name}")
        if status in {"preserve", "protected"}:
            self.preserved.append(name)
        elif status != "unchanged":
            self.steps.append(("file", (name, data, mode)))

    def plan_theme(self):
        for variable, suffix in [("XDG_CONFIG_HOME", ".config"), ("XDG_DATA_HOME", ".local/share")]:
            if (
                os.environ.get(variable)
                and Path(os.environ[variable]).resolve() != (self.files.home / suffix).resolve()
            ):
                self.blocks.append(
                    f"{variable} is nonstandard; refusing to deploy configuration to the wrong location"
                )
        for name, source in dotfile_sources():
            self.plan_file(name, source.read_bytes())
        if self.executable("bat") or any(entry["id"] == "bat" for entry in self.selected):
            self.steps.append(("bat-cache", None))
        if self.args.desktop:
            wallpaper = next(
                (entry for entry in self.selected if entry["id"] == WALLPAPER_ID), None
            )
            if wallpaper is None:
                self.blocks.append(
                    f"--desktop requires the {WALLPAPER_ID} catalog entry to be selected and trusted"
                )
            elif not self.executable("ryogami"):
                self.blocks.append(
                    "--desktop requires ryogami (the Ryoku wallpaper daemon) to be available"
                )
            else:
                self.steps.append(("desktop", str(self.wallpaper_path(wallpaper))))
        if self.args.fixed_theme:
            self.plan_fixed_theme()

    def plan_fixed_theme(self):
        if not self.executable("ryoku-shell"):
            self.blocks.append("--fixed-theme requires the Ryoku shell")
            return
        try:
            path = self.files.target(RYOKU_THEME_PATH)
            roles = ryoku_theme_roles()
            if path.exists() and (not path.is_dir() or not ryoku_theme_matches(path, roles)):
                self.blocks.append(
                    f"{RYOKU_THEME_PATH} already exists with different content; "
                    "preserving the existing palette"
                )
                return
            settings = self.files.target(".config/ryoku/ryogami.json")
            try:
                settings_doc = json.loads(Files.read_bounded(settings, 65536))
                theme = settings_doc.get("theme", {}) if isinstance(settings_doc, dict) else {}
            except (OSError, ValueError):
                theme = {}
            if not isinstance(theme, dict):
                theme = {}
            if (
                path.is_dir()
                and theme.get("policy") == "fixed"
                and theme.get("staticTheme") == RYOKU_THEME_NAME
            ):
                print(f"{paint('INSTALLED')} Ryoku fixed palette {RYOKU_THEME_NAME}")
                return
            if self.args.apply:
                runtime = os.environ.get("XDG_RUNTIME_DIR")
                if not runtime or not (Path(runtime) / "ryogami.sock").is_socket():
                    self.blocks.append("--fixed-theme requires an active Ryogami daemon")
                    return
            self.steps.append(("fixed-theme", {"name": RYOKU_THEME_NAME, "roles": roles}))
        except SafetyError as error:
            self.blocks.append(f"--fixed-theme: {error}")

    def apply_fixed_theme(self):
        roles = ryoku_theme_roles()
        path = self.files.target(RYOKU_THEME_PATH)
        created = not path.exists()
        if path.exists():
            if not path.is_dir() or not ryoku_theme_matches(path, roles):
                raise SafetyError(f"Ryoku palette changed during apply: {path}")
        else:
            saved = ryogami_call(
                "theme.designer.save",
                {"name": RYOKU_THEME_NAME, "dark": roles, "light": roles},
            )
            if saved.get("id") != RYOKU_THEME_NAME or not ryoku_theme_matches(path, roles):
                raise SafetyError("Ryogami did not save the requested fixed palette")
        current = ryogami_call("settings.get", {"keys": ["theme.policy", "theme.staticTheme"]}).get(
            "values", {}
        )
        if (
            created
            or current.get("theme.policy") != "fixed"
            or current.get("theme.staticTheme") != RYOKU_THEME_NAME
        ):
            ryogami_call(
                "settings.set",
                {
                    "values": {
                        "theme.policy": "fixed",
                        "theme.staticTheme": RYOKU_THEME_NAME,
                    }
                },
            )
        print(f"{paint('CONFIRMED')} Ryoku fixed palette {RYOKU_THEME_NAME}")

    def diff(self, requested: list[str]) -> None:
        names = list(dict.fromkeys(safe_diff_name(name) for name in requested))
        for variable, suffix in (
            ("XDG_CONFIG_HOME", ".config"),
            ("XDG_DATA_HOME", ".local/share"),
        ):
            if (
                os.environ.get(variable)
                and Path(os.environ[variable]).resolve() != (self.files.home / suffix).resolve()
            ):
                raise SafetyError(f"{variable} is nonstandard; refusing configuration diffs")

        inventory: dict[str, bytes | Path] = {}
        for entry in self.selected:
            for name, data, _ in command_files(entry):
                inventory[name] = data
        if not self.args.apps_only:
            inventory.update(dotfile_sources())
        for name in names:
            if name not in inventory:
                raise SafetyError(f"Unmanaged or unselected --diff path: {name}")

        output = []
        size = 0

        def append(text: str) -> None:
            nonlocal size
            size += len(text.encode("utf-8"))
            if size > DIFF_OUTPUT_LIMIT:
                raise SafetyError(f"Diff output exceeds {DIFF_OUTPUT_LIMIT} bytes")
            output.append(text)

        append(
            "Scrying only, nothing changes; replacement requires a separate --apply (--bind) with exact --replace.\n"
        )
        for name in names:
            source = inventory[name]
            try:
                if isinstance(source, Path):
                    parent = source
                    while parent != ROOT:
                        if parent.is_symlink():
                            raise SafetyError("Repository source is symlink-protected")
                        parent = parent.parent
                    desired = Files.read_bounded(source, DIFF_FILE_LIMIT)
                else:
                    desired = source
                    if len(desired) > DIFF_FILE_LIMIT:
                        raise SafetyError(f"Desired file exceeds {DIFF_FILE_LIMIT} bytes")
                target = self.files.target(name)
                try:
                    target.lstat()
                except FileNotFoundError:
                    current = None
                else:
                    current = Files.read_bounded(target, DIFF_FILE_LIMIT)
            except (OSError, SafetyError) as error:
                raise SafetyError(
                    f"Protected or unsuitable --diff path: {name} ({type(error).__name__})"
                ) from None
            desired_text = diff_text(desired, name)
            current_text = diff_text(current, name) if current is not None else ""
            if current is not None and current == desired:
                append(f"UNCHANGED {name}\n")
                continue
            append(f"{'MISSING (new)' if current is None else 'DIFF'} {name}\n")
            for line in difflib.unified_diff(
                current_text.splitlines(keepends=True),
                desired_text.splitlines(keepends=True),
                fromfile=f"current/{name}",
                tofile=f"desired/{name}",
            ):
                append(line)
                if not line.endswith("\n"):
                    append("\n\\ No newline at end of file\n")
        print("".join(output), end="")

    def install_app(self, entry: dict):
        method, package = entry["method"], entry["package"]
        version = entry.get("version", "")
        if method == "pacman":
            self.command(["sudo", "pacman", "-S", "--needed", package])
        elif method == "aur":
            self.command(["yay", "-S", "--needed", package])
        elif method == "flatpak":
            self.command(
                [
                    "flatpak",
                    "install",
                    "--user",
                    "--noninteractive",
                    "--assumeyes",
                    "flathub",
                    package,
                ]
            )
        elif method == "npm":
            self.command(
                [
                    "npm",
                    "install",
                    "--global",
                    "--prefix",
                    str(self.files.home / ".local/share/hallow/npm"),
                    f"{package}@{version}",
                ]
            )
        elif method == "pnpm":
            self.command(["pnpm", "add", "--global", f"{package}@{version}"])
        elif method == "uv":
            argv = ["uv", "tool", "install"]
            if entry.get("python"):
                argv.extend(["--python", entry["python"]])
            self.command([*argv, f"{package}=={version}"])
        elif method == "python-helper":
            relative, base, marker, command, wrapper = self.helper_paths(entry)
            self.files.directory(relative)
            self.files.put(str(marker.relative_to(self.files.home)), entry["id"].encode())
            if not (base / "bin/python").is_file():
                self.command(["uv", "venv", "--allow-existing", str(base)])
            self.command(
                [
                    "uv",
                    "pip",
                    "install",
                    "--python",
                    str(base / "bin/python"),
                    f"{package}=={version}",
                ]
            )
            if self.files.put(command, wrapper, 0o755) in {"preserve", "protected"}:
                raise SafetyError(f"Helper command conflict preserved: {command}")
        elif method in {"archive", "font"}:
            preserved = archives.install(entry, self.files)
            self.preserved.extend(preserved)
            if preserved:
                raise SafetyError(
                    "Archive installation preserved conflicts: " + ", ".join(preserved)
                )
            if method == "font":
                self.cache_font(entry)
        else:
            raise SafetyError(f"No installer for method: {method}")
        if entry["id"] == "llama-cpp-vulkan":
            marker = self.files.target(".local/state/hallow/vulkan-verified")
            result = self.run(["llama-cli", "--list-devices"], capture=True)
            print(result.stdout, end="")
            print(result.stderr, end="", file=sys.stderr)
            if result.returncode or not re.search(r"(?m)^\s*Vulkan\d+\s*:", result.stdout):
                marker.unlink(missing_ok=True)
                raise SafetyError(
                    "The Vulkan build was installed, but no working Vulkan device was detected; "
                    "check Ryoku/CachyOS GPU drivers before rerunning"
                )
            marker.parent.mkdir(mode=0o700, parents=True, exist_ok=True)
            marker.touch()
        if method == "python-helper":
            if not self.helper_installed(entry):
                raise SafetyError(f"{entry['id']}: helper verification failed")
        elif not self.is_installed(entry):
            # Package state was cached before apply; refresh the relevant manager only.
            self.pacman_packages = None
            self.manager_packages.clear()
            if not self.is_installed(entry):
                raise SafetyError(
                    f"{entry['id']}: package manager did not confirm the requested installation"
                )
        print(f"{paint('CONFIRMED')} {entry['id']}", flush=True)

    def apply(self):
        lock = self.files.target(".local/state/hallow/lock")
        lock.parent.mkdir(mode=0o700, parents=True, exist_ok=True)
        fd = os.open(lock, os.O_CREAT | os.O_RDWR | os.O_NOFOLLOW, 0o600)
        with os.fdopen(fd, "w") as stream:
            try:
                fcntl.flock(stream, fcntl.LOCK_EX | fcntl.LOCK_NB)
            except BlockingIOError:
                raise SafetyError(
                    "Another rite already holds the circle (setup lock); let it finish first"
                ) from None
            # Replan inside the lock, not from stale preflight state.
            self.steps.clear()
            self.blocks.clear()
            self.preserved.clear()
            self.dependencies.clear()
            self.pacman_packages = None
            self.manager_packages.clear()
            self.plan()
            if self.blocks:
                raise SafetyError(
                    "The omens changed since the scrying; nothing was bound "
                    "(no installation was started)"
                )
            for kind, payload in self.steps:
                if kind == "dependency":
                    self.command(["sudo", "pacman", "-S", "--needed", payload])
                elif kind == "flathub":
                    self.command(
                        [
                            "flatpak",
                            "remote-add",
                            "--user",
                            "--if-not-exists",
                            "flathub",
                            "https://dl.flathub.org/repo/flathub.flatpakrepo",
                        ]
                    )
                elif kind == "app":
                    self.install_app(payload)
                elif kind == "font-cache":
                    self.cache_font(payload)
                elif kind == "receipt-migrate":
                    archives.migrate_receipt(payload, self.files)
                elif kind == "file":
                    name, data, mode = payload
                    status = self.files.put(name, data, mode)
                    print(f"{paint(status.upper())} {name}")
                    if status in {"preserve", "protected"}:
                        self.preserved.append(name)
                elif kind == "desktop":
                    self.command(["ryogami", "wallpaper", "set", "--screen", "*", payload])
                elif kind == "fixed-theme":
                    self.apply_fixed_theme()
                elif kind == "bat-cache":
                    self.command(["bat", "cache", "--build"])
                elif kind == "git-delta-config":
                    self.configure_delta_pager()
        if self.preserved:
            print(
                f"The rite is sealed. {len(self.preserved)} old wards stand unbroken "
                "(preserved conflicts); review them before any --replace."
            )
        else:
            print("The rite is sealed. 🌸🕯️")

    def plan(self):
        if self.args.profile:
            print("CIRCLES " + ", ".join(self.args.profile))
        for entry in self.selected:
            self.plan_app(entry)
            for name, data, mode in command_files(entry):
                self.plan_file(name, data, mode)
        if not self.args.apps_only:
            self.plan_theme()
        for kind, payload in self.steps:
            if kind == "app":
                print(
                    f"{paint('INSTALL')} {payload['id']} via {payload['method']}: {payload['package']} {payload.get('version', '')}".rstrip()
                )
            elif kind not in {"file"}:
                print(f"PLAN {kind}: {payload or ''}")
        for block in self.blocks:
            print(paint("BLOCKED") + " " + block)
        print(
            f"The scrying shows {len(self.steps)} actions, {len(self.blocks)} blockers, "
            f"{len(self.preserved)} preserved conflicts."
            + ("" if getattr(self.args, "apply", False) else " Nothing is bound yet.")
        )


def completion_script(
    shell: str,
    parser: argparse.ArgumentParser,
    entries: list[dict],
    profile_map: dict[str, list[str]],
) -> str:
    flags = sorted({option for action in parser._actions for option in action.option_strings})
    ids = sorted({entry["id"] for entry in entries})
    names = sorted(profile_map)
    if shell == "zsh":
        return (
            "#compdef setup.sh\n"
            "_setup_sh() {\n"
            f"  local -a flags ids names\n"
            f"  flags=({' '.join(flags)})\n"
            f"  ids=({' '.join(ids)})\n"
            f"  names=({' '.join(names)})\n"
            '  case "$words[CURRENT-1]" in\n'
            "    --only|--summon|--skip|--banish|--trust|--invite) _values -s , 'catalog id' $ids; return ;;\n"
            "    --profile|--circle) _values -s , 'profile' $names; return ;;\n"
            "    --format) _values 'format' text json; return ;;\n"
            "    --completion) _values 'shell' bash zsh; return ;;\n"
            "  esac\n"
            "  _describe 'flag' flags\n"
            "}\n"
            "compdef _setup_sh setup.sh ./setup.sh\n"
        )
    return (
        "_setup_sh_complete() {\n"
        "  local cur prev\n"
        '  cur="${COMP_WORDS[COMP_CWORD]}"\n'
        '  prev="${COMP_WORDS[COMP_CWORD-1]}"\n'
        '  case "$prev" in\n'
        f'    --only|--summon|--skip|--banish|--trust|--invite) COMPREPLY=($(compgen -W "{" ".join(ids)}" -- "$cur")); return 0 ;;\n'
        f'    --profile|--circle) COMPREPLY=($(compgen -W "{" ".join(names)}" -- "$cur")); return 0 ;;\n'
        '    --format) COMPREPLY=($(compgen -W "text json" -- "$cur")); return 0 ;;\n'
        '    --completion) COMPREPLY=($(compgen -W "bash zsh" -- "$cur")); return 0 ;;\n'
        "  esac\n"
        f'  COMPREPLY=($(compgen -W "{" ".join(flags)}" -- "$cur"))\n'
        "}\n"
        "complete -F _setup_sh_complete setup.sh\n"
        "complete -F _setup_sh_complete ./setup.sh\n"
    )


# Guided setup: interactive prompts layered on top of the same preview-first path.
# They only run on an interactive terminal, never on bare pipes or redirects.


def _interactive_read(prompt: str) -> str:
    try:
        return input(prompt).strip()
    except EOFError:
        raise SafetyError("The rite was left unfinished; nothing was bound") from None


def ask_yes_no(question: str, default: bool) -> bool:
    suffix = "[Y/n] " if default else "[y/N] "
    while True:
        answer = _interactive_read(f"{question} {suffix}").lower()
        if not answer:
            return default
        if answer in {"y", "yes"}:
            return True
        if answer in {"n", "no"}:
            return False
        print("Answer y or n; the rite waits.")


def ask_profiles(profile_map: dict[str, list[str]]) -> list[str]:
    names = list(profile_map)
    print("\nThe circles of Hallow (available profiles):")
    for position, name in enumerate(names, 1):
        print(f"  {position:2}) {name} ({len(profile_map[name])} apps)")
    default = ["base"] if "base" in profile_map else [names[0]]
    prompt = (
        f"Choose your circles (numbers or names, comma-separated; 'all') [{','.join(default)}]: "
    )
    while True:
        answer = _interactive_read(prompt)
        if not answer:
            return default
        if answer.lower() == "all":
            return list(names)
        chosen: list[str] = []
        valid = True
        for token in re.split(r"[,\s]+", answer):
            if not token:
                continue
            if token.isdigit() and 1 <= int(token) <= len(names):
                chosen.append(names[int(token) - 1])
            elif token.lower() in profile_map:
                chosen.append(token.lower())
            else:
                valid = False
                print(f"No circle named {token!r}; choose again.")
                break
        if valid and chosen:
            return list(dict.fromkeys(chosen))


def ask_deploy_files() -> bool:
    return ask_yes_no(
        "Draw the sigils too? Deploy managed configuration files (Zsh, Starship, Fastfetch, Helix, Yazi, Kitty)",
        True,
    )


def ask_trust(entry: dict) -> bool:
    print()
    print(
        f"A stranger waits at the threshold: third-party source for {entry['id']} ({entry['package']})"
    )
    print(f"  {entry['source']}")
    return ask_yes_no("Invite it in for this rite?", False)


def ask_apply(setup) -> bool:
    if not setup.steps:
        print("Nothing to bind; the circle is already whole.")
        return False
    return ask_yes_no(f"Bind the rite now? ({len(setup.steps)} actions)", False)


def main(argv=None) -> int:
    if sys.version_info < (3, 11):
        raise SafetyError("Python 3.11+ is required")
    bare_run = argv is None or len(argv) == 0
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--apply",
        "--bind",
        action="store_true",
        help="Bind the rite: execute the plan. Without it, Hallow only scries (read-only)",
    )
    parser.add_argument(
        "--interactive",
        "-i",
        action="store_true",
        help="Guide the install with prompts; the default when ./setup.sh is run without arguments",
    )
    parser.add_argument(
        "--apply-plan", "--bind-plan", metavar="FILE", help="Bind a reviewed JSON plan"
    )
    parser.add_argument("--format", choices=("text", "json"), default=None)
    parser.add_argument(
        "--quiet",
        action="store_true",
        help="Omit already-satisfied INSTALLED/UNCHANGED lines from text-format preview output",
    )
    parser.add_argument(
        "--diff",
        "--scry",
        action="append",
        default=[],
        metavar="RELATIVE_PATH",
        help="Scry one exactly selected managed file: a read-only diff",
    )
    parser.add_argument(
        "--plan-out", "--inscribe", metavar="FILE", help="Inscribe the JSON plan to a new file"
    )
    parser.add_argument(
        "--list",
        "--grimoire",
        action="store_true",
        help="Open the grimoire: catalog entries with methods, notes, and sources",
    )
    parser.add_argument(
        "--validate-catalog",
        action="store_true",
        help="Check that the grimoire is sound, without planning",
    )
    parser.add_argument(
        "--status",
        "--vigil",
        action="store_true",
        help="Keep vigil: report read-only installation status",
    )
    parser.add_argument(
        "--doctor",
        "--divine",
        action="store_true",
        help="Divine the machine's readiness (read-only)",
    )
    parser.add_argument(
        "--profile",
        "--circle",
        action="append",
        default=[],
        metavar="NAME[,NAME]",
        help="Choose circles: checked-in application profiles",
    )
    parser.add_argument(
        "--only",
        "--summon",
        action="append",
        default=[],
        metavar="ID[,ID]",
        help="Summon specific catalog IDs or aliases",
    )
    parser.add_argument(
        "--skip",
        "--banish",
        action="append",
        default=[],
        metavar="ID[,ID]",
        help="Banish apps from the selection, including blocked entries",
    )
    parser.add_argument(
        "--trust",
        "--invite",
        action="append",
        default=[],
        metavar="ID[,ID]",
        help="Invite the named third-party sources across the threshold for this run",
    )
    group = parser.add_mutually_exclusive_group()
    group.add_argument("--apps-only", action="store_true")
    group.add_argument("--theme-only", action="store_true")
    parser.add_argument(
        "--replace",
        action="append",
        default=[],
        metavar="RELATIVE_PATH",
        help="Break one old ward: back up and replace exactly this conflicting home file; never symlinks",
    )
    desktop_group = parser.add_mutually_exclusive_group()
    desktop_group.add_argument(
        "--desktop",
        action="store_true",
        help="Set the Dracula-Sakura wallpaper via ryogami; Ryoku's matugen derives the live palette from it",
    )
    desktop_group.add_argument(
        "--fixed-theme",
        action="store_true",
        help="Save and select the fixed Dracula-Sakura palette through Ryogami",
    )
    parser.add_argument(
        "--completion",
        choices=("bash", "zsh"),
        help="Print a shell completion script for the given shell and exit",
    )
    args = parser.parse_args(argv)
    interactive = args.interactive or (bare_run and sys.stdin.isatty() and sys.stdout.isatty())
    if interactive:
        if not (sys.stdin.isatty() and sys.stdout.isatty()):
            parser.error("--interactive requires a terminal")
        if (
            args.apply
            or args.apply_plan
            or args.status
            or args.doctor
            or args.list
            or args.validate_catalog
            or args.completion
            or args.diff
            or args.plan_out
            or args.format == "json"
        ):
            parser.error(
                "--interactive cannot be combined with apply, reports, JSON output, or plan output"
            )
    if args.diff and any(
        (
            args.apply,
            args.apply_plan,
            args.format == "json",
            args.plan_out,
            args.status,
            args.doctor,
            args.list,
            args.validate_catalog,
            args.desktop,
            args.fixed_theme,
            args.replace,
            args.completion,
        )
    ):
        parser.error(
            "--diff cannot be combined with apply, JSON, plan output, reports, "
            "listing, desktop, completion, or replacement"
        )
    if args.validate_catalog:
        if any(
            (
                args.apply,
                args.apply_plan,
                args.format,
                args.plan_out,
                args.list,
                args.status,
                args.doctor,
                args.only,
                args.profile,
                args.skip,
                args.trust,
                args.apps_only,
                args.theme_only,
                args.replace,
                args.desktop,
                args.fixed_theme,
                args.completion,
            )
        ):
            parser.error("--validate-catalog cannot be combined with other options")
        print(f"The grimoire is sound: {len(catalog())} entries")
        return 0
    if args.apply_plan and any(
        (
            args.apply,
            args.status,
            args.doctor,
            args.list,
            args.format is not None,
            args.plan_out,
            args.only,
            args.skip,
            args.trust,
            args.profile,
            args.apps_only,
            args.theme_only,
            args.replace,
            args.desktop,
            args.fixed_theme,
            args.completion,
        )
    ):
        parser.error("--apply-plan cannot be combined with other plan options")
    if args.status and any(
        (
            args.apply,
            args.apply_plan,
            args.doctor,
            args.list,
            args.plan_out,
            args.replace,
            args.desktop,
            args.fixed_theme,
            args.completion,
        )
    ):
        parser.error(
            "--status cannot be combined with apply, planning, replacement, or desktop options"
        )
    if args.doctor and any(
        (
            args.apply,
            args.apply_plan,
            args.status,
            args.list,
            args.plan_out,
            args.only,
            args.skip,
            args.profile,
            args.trust,
            args.apps_only,
            args.theme_only,
            args.replace,
            args.desktop,
            args.fixed_theme,
            args.completion,
        )
    ):
        parser.error("--doctor cannot be combined with selection, apply, or planning options")
    if args.plan_out and args.format != "json":
        parser.error("--plan-out requires --format json")
    args.format = args.format or "text"
    approved = load_plan(args.apply_plan) if args.apply_plan else None
    if approved:
        for name, value in approved["intent"].items():
            setattr(args, "profile" if name == "profiles" else name, value)
        args.apply = True
    if args.only and not tokens(args.only):
        parser.error("--only requires at least one application")
    if args.profile and not tokens(args.profile):
        parser.error("--profile requires at least one profile")
    if (args.desktop or args.fixed_theme) and args.apps_only:
        parser.error("--desktop and --fixed-theme cannot be used with --apps-only")
    if args.theme_only and (args.only or args.profile or args.skip or args.trust):
        parser.error("Application selection flags cannot be used with --theme-only")
    entries = catalog()
    profile_map = profiles(entries)
    if args.completion:
        print(completion_script(args.completion, parser, entries, profile_map))
        return 0
    explicit_selection = bool(args.profile or args.only)
    if interactive and not explicit_selection:
        args.profile = ask_profiles(profile_map)
    if interactive and not (args.apps_only or args.theme_only):
        args.apps_only = not ask_deploy_files()
    profile_names = {name.lower() for name in tokens(args.profile)}
    unknown_profiles = profile_names - profile_map.keys()
    if unknown_profiles:
        hint = suggest(unknown_profiles, {name: name for name in profile_map})
        parser.error(
            f"Unknown --profile entries: {', '.join(sorted(unknown_profiles))}; use --list"
            + (f"; did you mean {hint}?" if hint else "")
        )
    args.profile = sorted(profile_names)
    aliases = {}
    for entry in entries:
        for name in [entry["id"], entry["name"], *entry.get("aliases", [])]:
            key = name.lower().strip()
            if key in aliases and aliases[key] != entry["id"]:
                raise SafetyError(f"Ambiguous catalog alias: {name}")
            aliases[key] = entry["id"]
    for flag in ("only", "skip", "trust"):
        raw = {name.lower() for name in tokens(getattr(args, flag))}
        unknown = raw - aliases.keys()
        if unknown:
            hint = suggest(unknown, aliases)
            parser.error(
                f"Unknown --{flag} entries: {', '.join(sorted(unknown))}; use --list"
                + (f"; did you mean {hint}?" if hint else "")
            )
        setattr(args, flag, [aliases[name] for name in raw])
    if interactive and not args.theme_only:
        trusted = tokens(args.trust)
        needed = [
            entry
            for entry in select(
                entries, intent(args), selected_profile_ids(profile_map, args.profile)
            )
            if entry.get("third_party") and entry["id"] not in trusted
        ]
        for entry in needed:
            if ask_trust(entry):
                args.trust.append(entry["id"])
        args.trust = sorted(set(args.trust))
    value = intent(args)
    filtered = select(entries, value, selected_profile_ids(profile_map, args.profile))
    if args.list:
        memberships = profile_memberships(profile_map)
        if args.format == "json":
            print(
                json.dumps(
                    {
                        "entries": [
                            {**entry, "profiles": memberships.get(entry["id"], [])}
                            for entry in filtered
                        ],
                        "kind": "catalog",
                    },
                    indent=2,
                    sort_keys=True,
                )
            )
        else:
            for entry in filtered:
                profile_note = (
                    "; profiles " + ",".join(memberships[entry["id"]])
                    if entry["id"] in memberships
                    else ""
                )
                print(
                    f"{entry['id']} [{entry['method']}{profile_note}] {entry['package']}\n  {entry['notes']}\n  {entry['source']}"
                )
        return 0
    setup = Setup(args)
    setup.selected = filtered
    if args.diff:
        setup.diff(args.diff)
        return 0
    if args.doctor:
        print_report(setup.doctor_document(), args.format)
        return 0
    if args.status:
        print_report(setup.status_document(), args.format)
        return 0
    if approved and approved["catalog_digest"] != catalog_digest():
        raise SafetyError("Plan catalog digest does not match this checkout")
    if args.apply and (os.geteuid() == 0 or not ryoku_cachyos()):
        raise SafetyError(
            "The rite binds only on Ryoku (CachyOS edition), as a non-root user. "
            "Scrying (preview) works on any host."
        )
    if approved and approved["selected_ids"] != sorted(entry["id"] for entry in setup.selected):
        raise SafetyError("Plan selection intent does not match the current catalog")
    if args.format == "json":
        with contextlib.redirect_stdout(None):
            setup.plan()
        document = plan_document(setup, value)
        output = plan_bytes(document)
        if args.plan_out:
            write_plan(args.plan_out, output)
        sys.stdout.buffer.write(output)
    elif approved:
        setup.apply()
        return 3 if setup.preserved else 0
    else:
        setup.plan()
    if setup.blocks:
        return 2
    if interactive:
        if ask_apply(setup):
            if os.geteuid() == 0 or not ryoku_cachyos():
                raise SafetyError(
                    "The rite binds only on Ryoku (CachyOS edition), as a non-root user. "
                    "Scrying (preview) works on any host."
                )
            args.apply = True
    if args.apply:
        setup.apply()
    return 3 if setup.preserved else 0


if __name__ == "__main__":
    try:
        raise SystemExit(main())
    except (SafetyError, OSError, ValueError, KeyError, subprocess.SubprocessError) as error:
        print(f"ERROR: {error}", file=sys.stderr)
        raise SystemExit(2)
    except KeyboardInterrupt:
        print(
            "The rite was interrupted. What was bound stays bound; rerun to reconcile.",
            file=sys.stderr,
        )
        raise SystemExit(130)
