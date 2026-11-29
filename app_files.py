"""User launchers for Flatpak CLI entry points."""


def launchers(entry: dict):
    identifier = entry["id"]
    if entry["method"] != "flatpak":
        return
    names = {"libreoffice": ["libreoffice", "soffice"]}.get(identifier, [])
    for name in names:
        yield (
            f".local/bin/{name}",
            f'#!/bin/sh\nexec flatpak run {entry["package"]} "$@"\n'.encode(),
            0o755,
        )
