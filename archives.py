"""Pinned HTTPS artifacts. Extract data, never archive paths, hooks, or device nodes."""

from __future__ import annotations

import hashlib
import json
from pathlib import Path
import platform
import posixpath
import shlex
import sys
import tarfile
import tempfile
import urllib.request

from safe_files import Files, SafetyError, digest, relative_path

MAX_DOWNLOAD = 512 * 1024 * 1024
MAX_EXPANDED = 2 * 1024 * 1024 * 1024

SPEC_VERSION = 1


def _sha256(value: object) -> bool:
    return (
        isinstance(value, str)
        and len(value) == 64
        and all(character in "0123456789abcdef" for character in value)
    )


def deployment_spec(entry: dict) -> str:
    identity = {
        "id": entry["id"],
        "method": entry["method"],
        "version": entry.get("version", ""),
    }
    artifact = artifact_for(entry)
    format_name = artifact.get("format", "tar")
    identity.update(
        architecture=machine_arch(),
        url=artifact["url"],
        sha256=artifact["sha256"],
        format=format_name,
        commands={
            command: str(relative_path(member)) for command, member in commands_for(entry).items()
        },
    )
    if format_name == "raw":
        identity["filename"] = str(relative_path(artifact["filename"]))
    # Only entries that declare copies carry the key, so existing receipts keep their identity.
    if entry.get("copies"):
        identity["copies"] = {
            str(relative_path(name)): str(relative_path(source))
            for name, source in copies_for(entry).items()
        }
    return digest(json.dumps(identity, sort_keys=True, separators=(",", ":")).encode())


def _archive_name(entry: dict, name: object) -> bool:
    if not isinstance(name, str):
        return False
    base = f".local/share/hallow/apps/{entry['id']}/"
    if name.startswith(base):
        suffix = name[len(base) :]
        parts = suffix.split("/")
        return len(parts) >= 2 and all(part not in {"", ".", ".."} for part in parts)
    prefix = ".local/bin/"
    return (
        name.startswith(prefix)
        and name[len(prefix) :] not in {"", ".", ".."}
        and "/" not in name[len(prefix) :]
    )


def read_receipt(entry: dict, files: Files) -> dict:
    path = files.target(receipt_path(entry))
    if not path.exists():
        return {}
    try:
        receipt = json.loads(files.read(path))
    except (ValueError, UnicodeError) as error:
        raise SafetyError(f"Invalid archive receipt: {path}") from error
    if (
        not isinstance(receipt, dict)
        or not _sha256(receipt.get("sha256"))
        or not _sha256(receipt.get("spec"))
        or not isinstance(receipt.get("files"), dict)
    ):
        raise SafetyError(f"Invalid archive receipt: {path}")
    _receipt_version(receipt)
    for name, record in receipt["files"].items():
        if not _archive_name(entry, name) or not _file_record(record):
            raise SafetyError(f"Invalid archive receipt: {path}")
    return receipt


def _receipt_version(receipt: dict) -> int:
    version = receipt.get("spec_version", 0)
    if (
        type(version) is not int
        or version not in {0, SPEC_VERSION}
        or (version == 0 and "spec_version" in receipt)
    ):
        raise SafetyError("Unsupported receipt identity version")
    return version


def _file_record(record: object) -> bool:
    return (
        isinstance(record, dict)
        and _sha256(record.get("sha256"))
        and type(record.get("mode")) is int
        and 0 <= record["mode"] <= 0o777
    )


def _receipt_identity_matches(entry: dict, receipt: dict) -> bool:
    expected = (
        deployment_spec(entry)
        if _receipt_version(receipt) == SPEC_VERSION
        else digest(json.dumps(entry, sort_keys=True).encode())
    )
    return receipt["sha256"] == artifact_for(entry)["sha256"] and receipt["spec"] == expected


def _deployed_files_match(receipt: dict, files: Files) -> bool:
    return bool(receipt["files"]) and all(
        files.target(name).is_file()
        and digest(files.read(files.target(name))) == record["sha256"]
        and (
            not record["mode"] & 0o111
            or files.target(name).stat().st_mode & 0o111 == record["mode"] & 0o111
        )
        for name, record in receipt["files"].items()
    )


def _receipt_bytes(receipt: dict) -> bytes:
    return json.dumps(receipt, sort_keys=True).encode() + b"\n"


def _save_receipt(entry: dict, files: Files, receipt: dict, original: bytes | None) -> None:
    relative = receipt_path(entry)
    path = files.target(relative)
    if original is None:
        if path.exists():
            raise SafetyError(f"Receipt changed during deployment: {relative}")
    elif files.read(path) != original:
        raise SafetyError(f"Receipt changed during deployment: {relative}")
    added = original is not None and relative not in files.replacements
    if added:
        files.replacements.add(relative)
    try:
        status = files.put(relative, _receipt_bytes(receipt))
    finally:
        if added:
            files.replacements.remove(relative)
    if status in {"preserve", "protected"}:
        raise SafetyError(f"Protected receipt: {relative}")


def machine_arch() -> str:
    return {"AMD64": "x86_64", "arm64": "aarch64"}.get(platform.machine(), platform.machine())


def artifact_for(entry: dict) -> dict:
    architecture = machine_arch()
    artifact = entry.get("artifacts", {}).get(architecture)
    if not artifact:
        raise SafetyError(f"{entry['id']}: no verified artifact for {architecture}")
    return artifact


def commands_for(entry: dict) -> dict[str, str]:
    return artifact_for(entry).get("commands", entry.get("commands", {}))


def copies_for(entry: dict) -> dict[str, str]:
    """Extra payload files that are byte-for-byte copies of another member.

    Some tools change behavior based on the name they run under (Granted's
    `assumego` is the `granted` binary under another name). A launcher always
    execs a real file, so the renamed copy has to exist in the payload.
    """
    return entry.get("copies", {})


def receipt_path(entry: dict) -> str:
    return f".local/state/hallow/receipts/{entry['id']}.json"


def installed(entry: dict, files: Files) -> bool:
    receipt = read_receipt(entry, files)
    return (
        bool(receipt)
        and _receipt_identity_matches(entry, receipt)
        and _deployed_files_match(receipt, files)
    )


def needs_receipt_migration(entry: dict, files: Files) -> bool:
    receipt = read_receipt(entry, files)
    return (
        bool(receipt)
        and _receipt_version(receipt) == 0
        and _receipt_identity_matches(entry, receipt)
        and _deployed_files_match(receipt, files)
    )


def migrate_receipt(entry: dict, files: Files) -> None:
    receipt = read_receipt(entry, files)
    relative = receipt_path(entry)
    original = files.read(files.target(relative)) if receipt else None
    if original is not None and json.loads(original) != receipt:
        raise SafetyError(f"Receipt changed during migration: {relative}")
    if (
        not receipt
        or not _receipt_identity_matches(entry, receipt)
        or not _deployed_files_match(receipt, files)
    ):
        raise SafetyError(f"Incompatible receipt: {relative}")
    if _receipt_version(receipt) == SPEC_VERSION:
        return
    updated = {**receipt, "spec_version": SPEC_VERSION, "spec": deployment_spec(entry)}
    _save_receipt(entry, files, updated, original)


def _report_progress(label: str, size: int, total: int | None) -> None:
    prefix = f"DOWNLOAD {label}: " if label else "DOWNLOAD: "
    amount = f"{size / (1024 * 1024):.1f} MiB"
    if total:
        amount += f" of {total / (1024 * 1024):.1f} MiB"
    print(f"{prefix}{amount}", file=sys.stderr, flush=True)


def download(artifact: dict, destination: Path, label: str = "") -> None:
    url = artifact["url"]
    if not url.startswith("https://"):
        raise SafetyError("Artifacts must use HTTPS")
    request = urllib.request.Request(url, headers={"User-Agent": "hallow"})
    checksum = hashlib.sha256()
    size = 0
    reported = 0
    progress_step = 8 * 1024 * 1024
    with urllib.request.urlopen(request, timeout=60) as response, destination.open("xb") as stream:
        if not response.url.startswith("https://"):
            raise SafetyError("Artifact redirected away from HTTPS")
        total = response.headers.get("Content-Length")
        total = int(total) if total and str(total).isdigit() else None
        while chunk := response.read(1024 * 1024):
            size += len(chunk)
            if size > MAX_DOWNLOAD:
                raise SafetyError("Artifact exceeds download size limit")
            checksum.update(chunk)
            stream.write(chunk)
            if size - reported >= progress_step:
                reported = size
                _report_progress(label, size, total)
    if size != reported:
        _report_progress(label, size, total)
    if checksum.hexdigest() != artifact["sha256"]:
        raise SafetyError("Artifact SHA256 mismatch; no payload has been installed")


def tar_payload(path: Path):
    with tarfile.open(path, "r:*") as archive:
        members = {}
        total = 0
        for member in archive:
            name = member.name.removeprefix("./").rstrip("/")
            if name in {"", "."}:
                continue
            relative_path(name)
            if name in members:
                raise SafetyError(f"Duplicate archive path: {name}")
            if not (member.isdir() or member.isfile() or member.issym() or member.islnk()):
                raise SafetyError(f"Unsupported archive entry: {name}")
            total += member.size
            if total > MAX_EXPANDED:
                raise SafetyError("Archive exceeds expanded size limit")
            members[name] = member
        for name, member in members.items():
            if member.isdir():
                continue
            target = member
            seen = set()
            while target.issym() or target.islnk():
                if target.name in seen:
                    raise SafetyError("Archive contains a cyclic link")
                seen.add(target.name)
                parent = posixpath.dirname(target.name) if target.issym() else ""
                if target.linkname.startswith("/"):
                    raise SafetyError("Archive contains an absolute link")
                link = posixpath.normpath(posixpath.join(parent, target.linkname))
                relative_path(link)
                if link not in members:
                    raise SafetyError(f"Archive link target missing: {link}")
                target = members[link]
            if not target.isfile():
                raise SafetyError(f"Archive link is not a regular file: {name}")
            stream = archive.extractfile(target)
            if stream is None:
                raise SafetyError(f"Cannot read archive member: {name}")
            with stream:
                data = stream.read(MAX_EXPANDED + 1)
            if len(data) > MAX_EXPANDED:
                raise SafetyError("Archive member exceeds size limit")
            # Internal links become regular copies, so no deployed link can escape.
            yield name, data, 0o755 if target.mode & 0o111 else 0o600


def payload_for(path: Path, artifact: dict):
    format_name = artifact.get("format", "tar")
    if format_name == "raw":
        name = str(relative_path(artifact["filename"]))
        yield name, path.read_bytes(), 0o755
    elif format_name == "deb":
        # A Debian package is an ar container; only its data archive is used.
        with path.open("rb") as stream:
            if stream.read(8) != b"!<arch>\n":
                raise SafetyError("Invalid Debian ar header")
            while header := stream.read(60):
                if len(header) != 60 or header[58:] != b"`\n":
                    raise SafetyError("Invalid Debian ar member")
                size = int(header[48:58].strip())
                name = header[:16].decode("ascii").strip().rstrip("/")
                if size < 0 or size > MAX_DOWNLOAD:
                    raise SafetyError("Invalid Debian ar member size")
                data = stream.read(size)
                if len(data) != size:
                    raise SafetyError("Truncated Debian ar member")
                if size % 2:
                    stream.read(1)
                if name in {"data.tar", "data.tar.gz", "data.tar.xz", "data.tar.bz2"}:
                    with tempfile.TemporaryDirectory(prefix="hallow-deb-") as temporary:
                        payload = Path(temporary) / name
                        payload.write_bytes(data)
                        yield from tar_payload(payload)
                    return
        raise SafetyError("Debian package contains no supported data archive")
    elif format_name == "tar":
        yield from tar_payload(path)
    else:
        raise SafetyError(f"Unsupported archive format: {format_name}")


def wrappers(entry: dict, home: Path) -> dict[str, bytes]:
    # runtime_libs names pacman dependencies (see Setup.dependency); pacman
    # packages always install to the standard system library path, so no
    # LD_LIBRARY_PATH shim is needed the way Homebrew's keg-only prefix required.
    base = home / ".local/share/hallow/apps" / entry["id"] / entry["version"]
    return {
        f".local/bin/{command}": (
            "#!/bin/sh\nexec " + shlex.quote(str(base / relative_path(member))) + ' "$@"\n'
        ).encode()
        for command, member in commands_for(entry).items()
    }


def _with_copies(payload, copies: dict[str, str], sources: dict):
    wanted = set(copies.values())
    for name, data, mode in payload:
        if name in wanted:
            sources[name] = (data, mode)
        yield name, data, mode
    for name, source in copies.items():
        if source not in sources:
            raise SafetyError(f"Archive does not contain the source of copy {name}: {source}")
        data, mode = sources[source]
        yield str(relative_path(name)), data, mode


def install(entry: dict, files: Files) -> list[str]:
    existing = read_receipt(entry, files)
    receipt_file = files.target(receipt_path(entry))
    original = files.read(receipt_file) if existing else None
    artifact = artifact_for(entry)
    outputs = {}
    preserved = []
    for name, data in wrappers(entry, files.home).items():
        if files.status(name, data) in {"preserve", "protected"}:
            raise SafetyError(
                f"Command path conflict: {name}; explicitly --replace it or preserve the existing tool"
            )
    with tempfile.TemporaryDirectory(prefix="hallow-download-") as temporary:
        path = Path(temporary) / "artifact"
        download(artifact, path, label=entry["id"])
        payload = payload_for(path, artifact)
        base = f".local/share/hallow/apps/{entry['id']}/{entry['version']}"
        members = set()
        expanded = 0
        copies = copies_for(entry)
        sources = {}
        for name, data, mode in _with_copies(payload, copies, sources):
            expanded += len(data)
            if expanded > MAX_EXPANDED:
                raise SafetyError("Payload exceeds expanded size limit")
            if name in members:
                raise SafetyError(f"Duplicate payload path: {name}")
            members.add(name)
            target = f"{base}/{name}"
            status = files.put(target, data, mode)
            if status in {"preserve", "protected"}:
                preserved.append(target)
            else:
                outputs[target] = {"sha256": digest(data), "mode": mode}
        for command, member in commands_for(entry).items():
            if member not in members:
                raise SafetyError(f"Archive does not contain declared command: {member}")
        for name, data in wrappers(entry, files.home).items():
            if files.put(name, data, 0o755) in {"preserve", "protected"}:
                preserved.append(name)
            else:
                outputs[name] = {"sha256": digest(data), "mode": 0o755}
    if not preserved:
        receipt = {
            "sha256": artifact["sha256"],
            "spec_version": SPEC_VERSION,
            "spec": deployment_spec(entry),
            "files": outputs,
        }
        _save_receipt(entry, files, receipt, original)
    return preserved
