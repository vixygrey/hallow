import contextlib
import hashlib
import json
import io
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tarfile
import tempfile
import tomllib
import unittest
import venv
from types import SimpleNamespace
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
sys.dont_write_bytecode = True

import archives
import setup

from safe_files import Files, SafetyError

ROOT = Path(__file__).resolve().parents[1]


class DeploymentSafety(unittest.TestCase):
    def setUp(self):
        self.temporary = tempfile.TemporaryDirectory()
        self.addCleanup(self.temporary.cleanup)
        self.home = Path(self.temporary.name)
        self.files = Files(self.home)

    def test_new_file_is_private_and_repeat_does_not_rewrite_it(self):
        self.assertEqual(self.files.put(".config/demo", b"new"), "create")
        path = self.home / ".config/demo"
        metadata = path.stat()
        self.assertEqual(metadata.st_mode & 0o777, 0o600)
        self.assertEqual(self.files.put(".config/demo", b"new"), "unchanged")
        self.assertEqual(path.stat().st_mtime_ns, metadata.st_mtime_ns)
        self.assertEqual(path.read_bytes(), b"new")

    def test_conflict_is_preserved_without_creating_a_backup(self):
        self.files.put(".config/demo", b"mine")
        self.assertEqual(self.files.put(".config/demo", b"repo"), "preserve")
        self.assertEqual((self.home / ".config/demo").read_bytes(), b"mine")
        self.assertFalse((self.home / ".local/state").exists())

    def test_explicit_replace_preserves_original_bytes_and_home_relative_path(self):
        self.files.put(".config/example/settings.json", b"original")
        replacing = Files(self.home, [".config/example/settings.json"])
        self.assertEqual(replacing.put(".config/example/settings.json", b"repo"), "replace")
        self.assertEqual((self.home / ".config/example/settings.json").read_bytes(), b"repo")
        (backup,) = replacing.backups
        self.assertEqual(backup.read_bytes(), b"original")
        self.assertTrue(str(backup).endswith("/.config/example/settings.json"))
        self.assertEqual(backup.stat().st_mode & 0o777, 0o600)

    def test_symlink_ancestor_is_protected_even_with_replace_consent(self):
        outside = self.home / "outside"
        outside.mkdir()
        (outside / "config").write_bytes(b"keep")
        (self.home / ".config").symlink_to(outside, target_is_directory=True)
        replacing = Files(self.home, [".config/config"])
        self.assertEqual(replacing.put(".config/config", b"overwrite"), "protected")
        self.assertEqual((outside / "config").read_bytes(), b"keep")

    def test_dangling_destination_symlink_is_never_followed(self):
        (self.home / "config").symlink_to(self.home / "missing")
        replacing = Files(self.home, ["config"])
        self.assertEqual(replacing.put("config", b"new"), "protected")
        self.assertFalse((self.home / "missing").exists())
        self.assertTrue((self.home / "config").is_symlink())

    def test_traversal_and_absolute_paths_are_rejected(self):
        for value in ["../escape", "/tmp/escape", ".config/../../escape"]:
            with self.subTest(value=value), self.assertRaises(SafetyError):
                self.files.target(value)

    def test_identical_launcher_gets_executable_permission_without_replacement(self):
        self.files.put(".local/bin/demo", b"#!/bin/sh\nexit 0\n")
        self.assertEqual(
            self.files.status(".local/bin/demo", b"#!/bin/sh\nexit 0\n", 0o755), "mode"
        )
        self.assertEqual(self.files.put(".local/bin/demo", b"#!/bin/sh\nexit 0\n", 0o755), "mode")
        self.assertTrue(os.access(self.home / ".local/bin/demo", os.X_OK))
        self.assertFalse(self.files.backups)


class ArchiveSafety(unittest.TestCase):
    def make_tar(self, entries):
        temporary = tempfile.TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        path = Path(temporary.name) / "bundle.tar.gz"
        with tarfile.open(path, "w:gz") as archive:
            for name, content, link in entries:
                info = tarfile.TarInfo(name)
                if link is not None:
                    info.type = tarfile.SYMTYPE
                    info.linkname = link
                    archive.addfile(info)
                else:
                    info.size = len(content)
                    info.mode = 0o4755
                    archive.addfile(info, io.BytesIO(content))
        return path

    def test_internal_library_link_becomes_regular_data_and_setuid_is_stripped(self):
        path = self.make_tar(
            [("lib/versioned.so", b"library", None), ("lib/current.so", b"", "versioned.so")]
        )
        result = list(archives.tar_payload(path))
        self.assertEqual(
            result, [("lib/versioned.so", b"library", 0o755), ("lib/current.so", b"library", 0o755)]
        )

    def test_absolute_and_parent_traversal_archive_paths_are_rejected(self):
        for name in ["/tmp/escape", "../escape", "folder/../../escape"]:
            with self.subTest(name=name):
                path = self.make_tar([(name, b"evil", None)])
                with self.assertRaises(SafetyError):
                    list(archives.tar_payload(path))

    def test_outward_and_cyclic_archive_links_are_rejected(self):
        for entries in [
            [("link", b"", "../escape")],
            [("link", b"", "/etc/passwd")],
            [("first", b"", "second"), ("second", b"", "first")],
        ]:
            with self.subTest(entries=entries):
                with self.assertRaises(SafetyError):
                    list(archives.tar_payload(self.make_tar(entries)))

    def test_debian_container_cannot_choose_a_temporary_output_path(self):
        with tempfile.TemporaryDirectory() as temporary:
            path = Path(temporary) / "package.deb"
            name = b"data.tar../oops"
            header = (
                name.ljust(16)
                + b"0".ljust(12)
                + b"0".ljust(6)
                + b"0".ljust(6)
                + b"100644".ljust(8)
                + b"1".ljust(10)
                + b"`\n"
            )
            path.write_bytes(b"!<arch>\n" + header + b"x\n")
            with self.assertRaises(SafetyError):
                list(archives.payload_for(path, {"format": "deb"}))


class DownloadProgress(unittest.TestCase):
    class _FakeResponse(io.BytesIO):
        def __init__(self, data: bytes, url: str, content_length: bool):
            super().__init__(data)
            self.url = url
            self.headers = {"Content-Length": str(len(data))} if content_length else {}

    def _download(self, size: int, content_length: bool):
        payload = b"a" * size
        artifact = {
            "url": "https://example.invalid/artifact.bin",
            "sha256": hashlib.sha256(payload).hexdigest(),
        }
        response = self._FakeResponse(payload, artifact["url"], content_length)
        with tempfile.TemporaryDirectory() as temporary:
            destination = Path(temporary) / "artifact"
            with (
                patch.object(archives.urllib.request, "urlopen", return_value=response),
                contextlib.redirect_stderr(io.StringIO()) as captured,
            ):
                archives.download(artifact, destination, label="widget")
            self.assertEqual(destination.read_bytes(), payload)
        return [line for line in captured.getvalue().splitlines() if line]

    def test_small_download_reports_a_single_final_line_with_total(self):
        lines = self._download(2 * 1024 * 1024, content_length=True)
        self.assertEqual(len(lines), 1)
        self.assertTrue(lines[0].startswith("DOWNLOAD widget:"))
        self.assertIn("of 2.0 MiB", lines[0])

    def test_large_download_reports_periodic_progress_without_a_total(self):
        lines = self._download(20 * 1024 * 1024, content_length=False)
        self.assertEqual(len(lines), 3)
        self.assertTrue(all(line.startswith("DOWNLOAD widget:") for line in lines))
        self.assertTrue(all("of " not in line for line in lines))
        self.assertEqual(lines[-1], "DOWNLOAD widget: 20.0 MiB")


class RyokuFixedThemeSafety(unittest.TestCase):
    def test_existing_named_palette_is_preserved_instead_of_replaced(self):
        with tempfile.TemporaryDirectory() as temporary:
            home = Path(temporary)
            path = home / setup.RYOKU_THEME_PATH
            path.mkdir(parents=True)
            scheme = path / "scheme.json"
            scheme.write_text('{"dark":{"mPrimary":"#abcdef"}}')
            with (
                patch.object(Path, "home", return_value=home),
                patch.object(setup.Setup, "executable", return_value="/usr/bin/ryoku-shell"),
            ):
                instance = setup.Setup(SimpleNamespace(replace=[], trust=[], apply=False))
                instance.plan_fixed_theme()
            self.assertEqual(instance.steps, [])
            self.assertIn("preserving the existing palette", instance.blocks[0])
            self.assertEqual(scheme.read_text(), '{"dark":{"mPrimary":"#abcdef"}}')


class CommandSafety(unittest.TestCase):
    def test_typo_and_empty_selection_do_not_fall_back_to_installing_everything(self):
        with tempfile.TemporaryDirectory() as temporary:
            for selection in ["", "not-a-real-app"]:
                result = subprocess.run(
                    [sys.executable, str(ROOT / "setup.py"), "--apps-only", "--only", selection],
                    env={
                        "HOME": temporary,
                        "PATH": "/usr/bin:/bin",
                        "PYTHONDONTWRITEBYTECODE": "1",
                    },
                    text=True,
                    capture_output=True,
                    check=False,
                )
                self.assertEqual(result.returncode, 2)
                self.assertEqual(list(Path(temporary).iterdir()), [])

    def test_profiles_expand_canonical_ids_and_allow_skip(self):
        environment = {"PATH": "/usr/bin:/bin", "PYTHONDONTWRITEBYTECODE": "1"}
        with tempfile.TemporaryDirectory() as temporary:
            result = subprocess.run(
                [
                    sys.executable,
                    str(ROOT / "setup.py"),
                    "--apps-only",
                    "--profile",
                    "base",
                    "--skip",
                    "git",
                    "--format",
                    "json",
                ],
                env={**environment, "HOME": temporary},
                text=True,
                capture_output=True,
                check=False,
            )
            document = json.loads(result.stdout)
            self.assertEqual(document["intent"]["profiles"], ["base"])
            self.assertIn("micro", document["selected_ids"])
            self.assertIn("helix", document["selected_ids"])
            self.assertNotIn("git", document["selected_ids"])

    def test_legacy_d2_package_requires_manual_conflict_review_before_apply(self):
        with tempfile.TemporaryDirectory() as temporary:
            with (
                patch.dict(os.environ, {"HOME": temporary}, clear=False),
                patch.object(setup.Setup, "pacman_installed", return_value={"d2-bin"}),
            ):
                app = setup.Setup(
                    SimpleNamespace(replace=[], trust=[], profile=[], apps_only=True, quiet=True)
                )
                app.selected = [next(entry for entry in setup.catalog() if entry["id"] == "d2")]
                with contextlib.redirect_stdout(io.StringIO()):
                    app.plan()
                self.assertTrue(any("d2-bin" in block for block in app.blocks))
                with contextlib.redirect_stdout(io.StringIO()), self.assertRaises(SafetyError):
                    app.apply()

    def test_existing_libreoffice_wrapper_is_preserved_and_blocks_apply(self):
        with tempfile.TemporaryDirectory() as temporary:
            home = Path(temporary)
            wrapper = home / ".local/bin/soffice"
            wrapper.parent.mkdir(parents=True)
            wrapper.write_text('#!/bin/sh\nexec flatpak run org.libreoffice.LibreOffice "$@"\n')
            with (
                patch.dict(os.environ, {"HOME": temporary}, clear=False),
                patch.object(setup.Setup, "pacman_installed", return_value=set()),
            ):
                app = setup.Setup(
                    SimpleNamespace(replace=[], trust=[], profile=[], apps_only=True, quiet=True)
                )
                app.selected = [
                    next(entry for entry in setup.catalog() if entry["id"] == "libreoffice")
                ]
                with contextlib.redirect_stdout(io.StringIO()):
                    app.plan()
                self.assertTrue(any("soffice" in block for block in app.blocks))
                with contextlib.redirect_stdout(io.StringIO()), self.assertRaises(SafetyError):
                    app.apply()
                self.assertIn("flatpak run", wrapper.read_text())

    def test_helix_selection_adds_hx_without_overwriting_existing_command(self):
        with tempfile.TemporaryDirectory() as temporary:
            with (
                patch.dict(os.environ, {"HOME": temporary}, clear=False),
                patch.object(setup.Setup, "pacman_installed", return_value={"helix"}),
            ):
                app = setup.Setup(
                    SimpleNamespace(replace=[], trust=[], profile=[], apps_only=True, quiet=True)
                )
                entry = next(entry for entry in setup.catalog() if entry["id"] == "helix")
                app.selected = [entry]
                with contextlib.redirect_stdout(io.StringIO()):
                    app.plan()
                self.assertEqual(app.app_status(entry)["state"], "missing")
                self.assertEqual([action["kind"] for action in setup.action_records(app)], ["file"])
                with contextlib.redirect_stdout(io.StringIO()):
                    app.apply()
                self.assertEqual(app.app_status(entry)["state"], "installed")
                command = Path(temporary) / ".local/bin/hx"
                self.assertTrue(os.access(command, os.X_OK))

                command.write_text("#!/bin/sh\nexit 7\n")
                with contextlib.redirect_stdout(io.StringIO()):
                    app.plan()
                self.assertEqual(app.app_status(entry)["state"], "command-conflict")
                self.assertTrue(any(".local/bin/hx conflicts" in block for block in app.blocks))
                with contextlib.redirect_stdout(io.StringIO()), self.assertRaises(SafetyError):
                    app.apply()
                self.assertEqual(command.read_text(), "#!/bin/sh\nexit 7\n")

    def test_managed_zsh_editor_requires_helix_and_preserves_explicit_values(self):
        with tempfile.TemporaryDirectory() as temporary:
            home = Path(temporary)
            bin_path = home / "bin"
            bin_path.mkdir()
            hx = bin_path / "hx"
            helix = bin_path / "helix"
            for command in (hx, helix):
                command.write_text("#!/bin/sh\nexit 0\n")
                command.chmod(0o755)
            environment = {
                "HOME": temporary,
                "PATH": str(bin_path),
            }
            script = (
                f'source {ROOT}/dotfiles/.config/vixygrey/setup.zsh; print -r -- "$EDITOR $VISUAL"'
            )
            for available, values, expected in [
                (True, {}, "hx hx"),
                (False, {}, "micro micro"),
                (True, {"EDITOR": "vim", "VISUAL": "emacs"}, "vim emacs"),
            ]:
                with self.subTest(available=available, values=values):
                    if not available:
                        helix.chmod(0o644)
                    else:
                        helix.chmod(0o755)
                    result = subprocess.run(
                        [shutil.which("zsh"), "-fc", script],
                        env={**environment, **values},
                        text=True,
                        capture_output=True,
                        check=False,
                    )
                    self.assertEqual(result.returncode, 0, result.stderr)
                    self.assertEqual(result.stdout.strip(), expected)

    def test_managed_zsh_selects_the_private_palette_and_preserves_user_config(self):
        with tempfile.TemporaryDirectory() as temporary:
            home = Path(temporary)
            managed = home / ".config/vixygrey/starship.toml"
            managed.parent.mkdir(parents=True)
            managed.write_bytes((ROOT / "dotfiles/.config/starship.toml").read_bytes())
            active = home / ".config/starship.toml"
            active.write_text('palette = "mythos"\n')
            script = (
                f"source {ROOT}/dotfiles/.config/vixygrey/setup.zsh; "
                'print -r -- "${STARSHIP_CONFIG:-$HOME/.config/starship.toml}"'
            )
            for present, user_config, expected in [
                (True, None, "dracula_sakura"),
                (True, str(active), "mythos"),
                (False, None, "mythos"),
            ]:
                with self.subTest(present=present, user_config=user_config):
                    if not present:
                        managed.unlink()
                    environment = {"HOME": temporary, "PATH": "/usr/bin:/bin"}
                    if user_config is not None:
                        environment["STARSHIP_CONFIG"] = user_config
                    result = subprocess.run(
                        [shutil.which("zsh"), "-fc", script],
                        env=environment,
                        text=True,
                        capture_output=True,
                        check=False,
                    )
                    self.assertEqual(result.returncode, 0, result.stderr)
                    chosen = Path(result.stdout.strip())
                    self.assertEqual(tomllib.loads(chosen.read_text())["palette"], expected)

    def test_fastfetch_uses_private_config_in_terminal_not_agent(self):
        with tempfile.TemporaryDirectory() as temporary:
            home = Path(temporary)
            config = home / ".config/vixygrey/fastfetch/config.jsonc"
            config.parent.mkdir(parents=True)
            config.write_bytes((ROOT / "dotfiles/.config/fastfetch/config.jsonc").read_bytes())
            binary = home / "bin/fastfetch"
            binary.parent.mkdir()
            binary.write_text('#!/bin/sh\nprintf "%s\\n" "$@" > "$FASTFETCH_LOG"\n')
            binary.chmod(0o755)
            log = home / "fastfetch.log"
            environment = {
                "HOME": temporary,
                "PATH": str(binary.parent),
                "FASTFETCH_LOG": str(log),
            }
            for agent in (False, True):
                with self.subTest(agent=agent):
                    master, slave = os.openpty()
                    try:
                        process = subprocess.Popen(
                            [
                                shutil.which("zsh"),
                                "-fic",
                                f"source {ROOT}/dotfiles/.config/vixygrey/setup.zsh",
                            ],
                            env=environment | ({"AI_AGENT": "1"} if agent else {}),
                            stdin=slave,
                            stdout=slave,
                            stderr=subprocess.PIPE,
                        )
                        os.close(slave)
                        slave = -1
                        _, stderr = process.communicate(timeout=10)
                        self.assertEqual(process.returncode, 0, stderr.decode())
                        if agent:
                            self.assertFalse(log.exists())
                        else:
                            self.assertEqual(
                                log.read_text().splitlines(), ["--config", str(config)]
                            )
                            log.unlink()
                    finally:
                        os.close(master)
                        if slave >= 0:
                            os.close(slave)

    def test_existing_flatpak_install_is_detected_without_running_mutating_cli(self):
        with tempfile.TemporaryDirectory() as temporary:
            metadata = (
                Path(temporary)
                / ".local/share/flatpak/app/com.bitwarden.desktop/current/active/metadata"
            )
            metadata.parent.mkdir(parents=True)
            metadata.write_text("[Application]\nname=com.bitwarden.desktop\n")
            with patch.dict(
                os.environ,
                {"HOME": temporary, "XDG_DATA_HOME": f"{temporary}/.local/share"},
                clear=False,
            ):
                app = setup.Setup(
                    SimpleNamespace(replace=[], trust=[], profile=[], apps_only=True, quiet=True)
                )
                entry = next(entry for entry in setup.catalog() if entry["id"] == "bitwarden")
                with (
                    patch.object(app, "executable", return_value="/usr/bin/flatpak"),
                    patch.object(
                        app, "run", side_effect=AssertionError("Flatpak CLI mutates HOME")
                    ),
                ):
                    self.assertTrue(app.is_installed(entry))
                self.assertEqual(
                    metadata.read_text(), "[Application]\nname=com.bitwarden.desktop\n"
                )

    def test_unexpected_user_flatpak_remote_blocks_install_without_cli_probe(self):
        with tempfile.TemporaryDirectory() as temporary:
            config = Path(temporary) / ".local/share/flatpak/repo/config"
            config.parent.mkdir(parents=True)
            config.write_text('[remote "flathub"]\nurl=https://example.invalid/\n')
            with patch.dict(
                os.environ,
                {"HOME": temporary, "XDG_DATA_HOME": f"{temporary}/.local/share"},
                clear=False,
            ):
                app = setup.Setup(
                    SimpleNamespace(replace=[], trust=[], profile=[], apps_only=True, quiet=True)
                )
                app.selected = [
                    next(entry for entry in setup.catalog() if entry["id"] == "bitwarden")
                ]
                with (
                    patch.object(app, "executable", return_value="/usr/bin/flatpak"),
                    patch.object(
                        app, "run", side_effect=AssertionError("Flatpak CLI mutates HOME")
                    ),
                    contextlib.redirect_stdout(io.StringIO()),
                ):
                    app.plan()
                self.assertIn(
                    "User flathub remote has an unexpected URL; refusing to use or replace it",
                    app.blocks,
                )
                self.assertEqual(
                    config.read_text(), '[remote "flathub"]\nurl=https://example.invalid/\n'
                )

    def test_list_filters_by_profile_and_only_and_supports_json(self):
        environment = {"PATH": "/usr/bin:/bin", "PYTHONDONTWRITEBYTECODE": "1"}
        with tempfile.TemporaryDirectory() as temporary:
            unfiltered = subprocess.run(
                [sys.executable, str(ROOT / "setup.py"), "--list"],
                env={**environment, "HOME": temporary},
                text=True,
                capture_output=True,
                check=False,
            )
            filtered = subprocess.run(
                [sys.executable, str(ROOT / "setup.py"), "--list", "--profile", "base"],
                env={**environment, "HOME": temporary},
                text=True,
                capture_output=True,
                check=False,
            )
            self.assertEqual(filtered.returncode, 0, filtered.stderr)
            self.assertLess(len(filtered.stdout), len(unfiltered.stdout))
            self.assertIn("micro [", filtered.stdout)
            self.assertNotIn("obsidian [", filtered.stdout)
            json_result = subprocess.run(
                [
                    sys.executable,
                    str(ROOT / "setup.py"),
                    "--list",
                    "--only",
                    "micro,rust",
                    "--format",
                    "json",
                ],
                env={**environment, "HOME": temporary},
                text=True,
                capture_output=True,
                check=False,
            )
            self.assertEqual(json_result.returncode, 0, json_result.stderr)
            document = json.loads(json_result.stdout)
            self.assertEqual(document["kind"], "catalog")
            self.assertEqual(
                sorted(entry["id"] for entry in document["entries"]), ["micro", "rust"]
            )
            self.assertEqual(
                next(entry for entry in document["entries"] if entry["id"] == "micro")["profiles"],
                ["base"],
            )
            self.assertEqual(list(Path(temporary).iterdir()), [])

    def test_unknown_selection_and_profile_entries_suggest_close_matches(self):
        environment = {"PATH": "/usr/bin:/bin", "PYTHONDONTWRITEBYTECODE": "1"}
        with tempfile.TemporaryDirectory() as temporary:
            only_result = subprocess.run(
                [sys.executable, str(ROOT / "setup.py"), "--apps-only", "--only", "mcro"],
                env={**environment, "HOME": temporary},
                text=True,
                capture_output=True,
                check=False,
            )
            self.assertEqual(only_result.returncode, 2)
            self.assertIn("did you mean micro", only_result.stderr)
            profile_result = subprocess.run(
                [sys.executable, str(ROOT / "setup.py"), "--apps-only", "--profile", "develper"],
                env={**environment, "HOME": temporary},
                text=True,
                capture_output=True,
                check=False,
            )
            self.assertEqual(profile_result.returncode, 2)
            self.assertIn("did you mean developer", profile_result.stderr)
            unrelated_result = subprocess.run(
                [sys.executable, str(ROOT / "setup.py"), "--apps-only", "--only", "zzzzzzzzzzz"],
                env={**environment, "HOME": temporary},
                text=True,
                capture_output=True,
                check=False,
            )
            self.assertEqual(unrelated_result.returncode, 2)
            self.assertNotIn("did you mean", unrelated_result.stderr)
            self.assertEqual(list(Path(temporary).iterdir()), [])

    def test_completion_prints_a_script_and_rejects_other_modes(self):
        environment = {"PATH": "/usr/bin:/bin", "PYTHONDONTWRITEBYTECODE": "1"}
        with tempfile.TemporaryDirectory() as temporary:
            for shell, markers in (
                ("bash", ("_setup_sh_complete", "--only", "micro")),
                ("zsh", ("#compdef setup.sh", "--only", "micro")),
            ):
                with self.subTest(shell=shell):
                    result = subprocess.run(
                        [sys.executable, str(ROOT / "setup.py"), "--completion", shell],
                        env={**environment, "HOME": temporary},
                        text=True,
                        capture_output=True,
                        check=False,
                    )
                    self.assertEqual(result.returncode, 0, result.stderr)
                    for marker in markers:
                        self.assertIn(marker, result.stdout)
            blocked = subprocess.run(
                [sys.executable, str(ROOT / "setup.py"), "--completion", "bash", "--status"],
                env={**environment, "HOME": temporary},
                text=True,
                capture_output=True,
                check=False,
            )
            self.assertEqual(blocked.returncode, 2)
            self.assertEqual(list(Path(temporary).iterdir()), [])

    def test_profiles_reject_unknown_names_and_invalid_members(self):
        with tempfile.TemporaryDirectory() as temporary:
            environment = {
                "HOME": temporary,
                "PATH": "/usr/bin:/bin",
                "PYTHONDONTWRITEBYTECODE": "1",
            }
            result = subprocess.run(
                [
                    sys.executable,
                    str(ROOT / "setup.py"),
                    "--apps-only",
                    "--profile",
                    "missing",
                ],
                env=environment,
                text=True,
                capture_output=True,
                check=False,
            )
            self.assertEqual(result.returncode, 2)
            self.assertIn("Unknown --profile entries: missing", result.stderr)
            self.assertEqual(list(Path(temporary).iterdir()), [])

            original = setup.PROFILE_PATH
            path = Path(temporary) / "profiles.json"
            entries = [{"id": "git", "name": "Git", "aliases": ["git-alias"]}]
            try:
                for values, message in [
                    ({"valid": ["git", "git"]}, "unique non-empty"),
                    ({"valid": ["git-alias"]}, "canonical IDs"),
                    ({"valid": ["unknown"]}, "unknown profile member"),
                ]:
                    path.write_text(json.dumps(values))
                    setup.PROFILE_PATH = path
                    with self.subTest(values=values), self.assertRaisesRegex(SafetyError, message):
                        setup.profiles(entries)
            finally:
                setup.PROFILE_PATH = original

    def test_xdg_home_aliases_match_the_same_canonical_home_without_writes(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            home = root / "real"
            home.mkdir()
            alias = root / "alias"
            alias.symlink_to(home, target_is_directory=True)
            result = subprocess.run(
                [sys.executable, str(ROOT / "setup.py"), "--theme-only"],
                env={
                    "HOME": str(alias),
                    "PATH": "/usr/bin:/bin",
                    "XDG_CONFIG_HOME": str(alias / ".config"),
                    "XDG_DATA_HOME": str(alias / ".local/share"),
                },
                text=True,
                capture_output=True,
                check=False,
            )
            self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
            self.assertEqual(list(home.iterdir()), [])

    def test_vendor_install_plan_requires_explicit_approval_without_writes(self):
        with tempfile.TemporaryDirectory() as temporary:
            for approval, expected in [([], 2), (["--trust", "omp"], 0)]:
                result = subprocess.run(
                    [
                        sys.executable,
                        str(ROOT / "setup.py"),
                        "--apps-only",
                        "--only",
                        "omp",
                        *approval,
                    ],
                    env={"HOME": temporary, "PATH": "/usr/bin:/bin"},
                    text=True,
                    capture_output=True,
                    check=False,
                )
                self.assertEqual(result.returncode, expected, result.stdout + result.stderr)
                self.assertEqual(list(Path(temporary).iterdir()), [])

    def test_status_reports_stale_receipts_conflicts_and_preserved_files_without_writes(self):
        with tempfile.TemporaryDirectory() as temporary:
            home = Path(temporary)
            receipt = home / ".local/state/vixygrey-setup/receipts/omp.json"
            receipt.parent.mkdir(parents=True)
            receipt.write_text("{}")
            command = home / ".local/bin/omp"
            command.parent.mkdir(parents=True)
            command.write_text("mine")
            managed = home / ".config/ryoku/user_edits/kitty/kitty.conf"
            managed.parent.mkdir(parents=True)
            managed.write_text("mine")
            before = {
                path.relative_to(home): path.read_bytes()
                for path in home.rglob("*")
                if path.is_file()
            }
            environment = {
                "HOME": temporary,
                "PATH": "/usr/bin:/bin",
                "PYTHONDONTWRITEBYTECODE": "1",
            }
            result = subprocess.run(
                [
                    sys.executable,
                    str(ROOT / "setup.py"),
                    "--status",
                    "--only",
                    "omp",
                    "--trust",
                    "omp",
                    "--format",
                    "json",
                ],
                env=environment,
                text=True,
                capture_output=True,
                check=False,
            )
            self.assertEqual(result.returncode, 0, result.stderr)
            document = json.loads(result.stdout)
            self.assertEqual(
                document["apps"], [{"id": "omp", "method": "archive", "state": "stale-receipt"}]
            )
            self.assertIn(
                {"path": ".config/ryoku/user_edits/kitty/kitty.conf", "state": "preserved"},
                document["files"],
            )
            after = {
                path.relative_to(home): path.read_bytes()
                for path in home.rglob("*")
                if path.is_file()
            }
            self.assertEqual(after, before)
            receipt.unlink()
            before = {
                path.relative_to(home): path.read_bytes()
                for path in home.rglob("*")
                if path.is_file()
            }
            result = subprocess.run(
                [
                    sys.executable,
                    str(ROOT / "setup.py"),
                    "--status",
                    "--only",
                    "omp",
                    "--trust",
                    "omp",
                    "--format",
                    "json",
                ],
                env=environment,
                text=True,
                capture_output=True,
                check=False,
            )
            self.assertEqual(result.returncode, 0, result.stderr)
            self.assertEqual(json.loads(result.stdout)["apps"][0]["state"], "command-conflict")
            after = {
                path.relative_to(home): path.read_bytes()
                for path in home.rglob("*")
                if path.is_file()
            }
            self.assertEqual(after, before)

    def test_status_and_doctor_are_json_read_only_and_reject_apply(self):
        with tempfile.TemporaryDirectory() as temporary:
            environment = {
                "HOME": temporary,
                "PATH": "/usr/bin:/bin",
                "PYTHONDONTWRITEBYTECODE": "1",
            }
            for arguments, kind in [
                (["--status", "--apps-only", "--only", "omp", "--trust", "omp"], "status"),
                (["--doctor"], "doctor"),
            ]:
                result = subprocess.run(
                    [sys.executable, str(ROOT / "setup.py"), *arguments, "--format", "json"],
                    env=environment,
                    text=True,
                    capture_output=True,
                    check=False,
                )
                self.assertEqual(result.returncode, 0, result.stderr)
                self.assertEqual(json.loads(result.stdout)["kind"], kind)
                self.assertEqual(list(Path(temporary).iterdir()), [])
            result = subprocess.run(
                [sys.executable, str(ROOT / "setup.py"), "--status", "--apply"],
                env=environment,
                text=True,
                capture_output=True,
                check=False,
            )
            self.assertEqual(result.returncode, 2)
            self.assertIn("--status cannot be combined", result.stderr)
            self.assertEqual(list(Path(temporary).iterdir()), [])

    def test_saved_profile_plan_applies_the_reviewed_selection(self):
        with tempfile.TemporaryDirectory() as temporary:
            home = Path(temporary) / "home"
            home.mkdir()
            binary = home / ".local/bin"
            binary.mkdir(parents=True)
            remote = home / ".local/share/flatpak/repo/config"
            remote.parent.mkdir(parents=True)
            remote.write_text('[remote "flathub"]\nurl=https://dl.flathub.org/repo/\n')
            metadata = (
                home / ".local/share/flatpak/app/com.bitwarden.desktop/current/active/metadata"
            )
            metadata.parent.mkdir(parents=True)
            flatpak = binary / "flatpak"
            flatpak.write_text(
                "#!/bin/sh\n"
                'case "$1" in\n'
                "  install) for argument do :; done; "
                'printf "%s\\n" "$argument" > "$FLATPAK_INSTALLED"; '
                'printf "[Application]\\n" > "$FLATPAK_METADATA" ;;\n'
                "  *) exit 1 ;;\n"
                "esac\n"
            )
            flatpak.chmod(0o755)
            installed = Path(temporary) / "flatpak-installed"
            plan = Path(temporary) / "plan.json"
            excluded = set(setup.profiles(setup.catalog())["desktop"]) - {"bitwarden"}
            environment = {
                "HOME": str(home),
                "PATH": str(binary),
                "PYTHONDONTWRITEBYTECODE": "1",
                "FLATPAK_INSTALLED": str(installed),
                "FLATPAK_METADATA": str(metadata),
            }
            result = subprocess.run(
                [
                    sys.executable,
                    str(ROOT / "setup.py"),
                    "--apps-only",
                    "--profile",
                    "desktop",
                    "--skip",
                    ",".join(sorted(excluded)),
                    "--format",
                    "json",
                    "--plan-out",
                    str(plan),
                ],
                env=environment,
                text=True,
                capture_output=True,
                check=False,
            )
            self.assertEqual(result.returncode, 0, result.stderr)
            reviewed = plan.read_bytes()
            self.assertEqual(json.loads(reviewed)["selected_ids"], ["bitwarden"])
            self.assertFalse(installed.exists())
            with (
                patch.dict(os.environ, environment, clear=True),
                patch.object(setup, "ryoku_cachyos", return_value=True),
                patch.object(setup.os, "geteuid", return_value=1000),
                contextlib.redirect_stdout(io.StringIO()),
            ):
                self.assertEqual(setup.main(["--apply-plan", str(plan)]), 0)
            self.assertEqual(installed.read_text(), "com.bitwarden.desktop\n")
            self.assertEqual(metadata.read_text(), "[Application]\n")
            self.assertEqual(plan.read_bytes(), reviewed)
            self.assertFalse((home / ".config").exists())
            self.assertEqual(sorted(path.name for path in binary.iterdir()), ["flatpak"])

    def test_json_plan_serialization_and_tamper_rejection(self):
        with tempfile.TemporaryDirectory() as temporary:
            home = Path(temporary) / "home"
            home.mkdir()
            plan = Path(temporary) / "plan.json"
            command = [
                sys.executable,
                str(ROOT / "setup.py"),
                "--apps-only",
                "--only",
                "omp",
                "--trust",
                "omp",
                "--format",
                "json",
                "--plan-out",
                str(plan),
            ]
            environment = {
                "HOME": str(home),
                "PATH": "/usr/bin:/bin",
                "PYTHONDONTWRITEBYTECODE": "1",
            }
            result = subprocess.run(
                command, env=environment, text=True, capture_output=True, check=False
            )
            self.assertEqual(result.returncode, 0, result.stderr)
            document = json.loads(result.stdout)
            self.assertEqual(document["selected_ids"], ["omp"])
            self.assertIn("actions", document)
            self.assertEqual(json.loads(plan.read_text()), document)
            document["catalog_digest"] = "0" * 64
            plan.write_text(json.dumps(document))
            result = subprocess.run(
                [sys.executable, str(ROOT / "setup.py"), "--apply-plan", str(plan)],
                env=environment,
                text=True,
                capture_output=True,
                check=False,
            )
            self.assertEqual(result.returncode, 2)
            self.assertEqual(list(home.iterdir()), [])

    def test_catalog_validator_is_offline_and_does_not_write_home(self):
        with tempfile.TemporaryDirectory() as temporary:
            result = subprocess.run(
                [sys.executable, str(ROOT / "setup.py"), "--validate-catalog"],
                env={"HOME": temporary, "PATH": "/usr/bin:/bin", "PYTHONDONTWRITEBYTECODE": "1"},
                text=True,
                capture_output=True,
                check=False,
            )
            self.assertEqual(result.returncode, 0, result.stderr)
            self.assertEqual(list(Path(temporary).iterdir()), [])

    def test_runtime_libs_requires_archive_or_pacman_method_and_valid_formula(self):
        base = {
            "id": "demo",
            "name": "demo",
            "method": "flatpak",
            "package": "demo",
            "source": "https://example.invalid/demo",
            "notes": "",
            "third_party": False,
        }
        with self.assertRaises(SafetyError):
            setup.validate_catalog([{**base, "runtime_libs": ["openssl-3"]}])
        pacman_base = {**base, "method": "pacman"}
        with self.assertRaises(SafetyError):
            setup.validate_catalog([{**pacman_base, "runtime_libs": ["Not Valid!"]}])
        setup.validate_catalog([{**pacman_base, "runtime_libs": ["openssl-3"]}])
        architecture = archives.machine_arch()
        archive_base = {
            **base,
            "method": "archive",
            "version": "1.0.0",
            "artifacts": {
                architecture: {
                    "url": "https://example.invalid/demo.tar.gz",
                    "sha256": "0" * 64,
                },
                ("aarch64" if architecture == "x86_64" else "x86_64"): {
                    "url": "https://example.invalid/demo-other.tar.gz",
                    "sha256": "0" * 64,
                },
            },
            "commands": {"demo": "bin/demo"},
        }
        with self.assertRaises(SafetyError):
            setup.validate_catalog([{**archive_base, "runtime_libs": ["Not Valid!"]}])
        setup.validate_catalog([{**archive_base, "runtime_libs": ["openssl-3"]}])


class PythonHelperStatus(unittest.TestCase):
    def setUp(self):
        temporary = tempfile.TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        self.home = Path(temporary.name)
        self.environment = {
            "HOME": str(self.home),
            "PATH": "",
            "PYTHONDONTWRITEBYTECODE": "1",
        }
        self.entry = next(entry for entry in setup.catalog() if entry["id"] == "yaml-py")
        with patch.dict(os.environ, self.environment, clear=True):
            application = setup.Setup(SimpleNamespace(replace=[], trust=[]))
        _, self.base, self.marker, command, wrapper = application.helper_paths(self.entry)
        venv.EnvBuilder(with_pip=False, symlinks=True).create(self.base)
        self.python = self.base / "bin/python"
        result = subprocess.run(
            [str(self.python), "-c", 'import sysconfig; print(sysconfig.get_path("purelib"))'],
            env=self.environment,
            text=True,
            capture_output=True,
            check=True,
        )
        distribution = Path(result.stdout.strip()) / f"PyYAML-{self.entry['version']}.dist-info"
        distribution.mkdir(parents=True)
        self.metadata = distribution / "METADATA"
        self.metadata.write_text(
            f"Metadata-Version: 2.1\nName: PyYAML\nVersion: {self.entry['version']}\n"
        )
        self.marker.write_text(self.entry["id"])
        self.command = self.home / command
        self.command.parent.mkdir(parents=True)
        self.command.write_bytes(wrapper)
        self.command.chmod(0o755)
        manager = self.command.with_name("uv")
        manager.write_text('#!/bin/sh\n: > "$HOME/uv-was-called"\nexit 97\n')
        manager.chmod(0o755)

    def snapshot(self):
        return {
            path.relative_to(self.home): (
                path.lstat().st_mode,
                path.lstat().st_mtime_ns,
                os.readlink(path)
                if path.is_symlink()
                else path.read_bytes()
                if path.is_file()
                else None,
            )
            for path in self.home.rglob("*")
        }

    def status(self, *approval):
        before = self.snapshot()
        result = subprocess.run(
            [
                sys.executable,
                str(ROOT / "setup.py"),
                "--status",
                "--apps-only",
                "--only",
                "yaml-py",
                "--format",
                "json",
                *approval,
            ],
            env=self.environment,
            text=True,
            capture_output=True,
            check=False,
        )
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(self.snapshot(), before)
        return json.loads(result.stdout)["apps"][0]["state"]

    def test_installed_helper_needs_no_source_approval(self):
        self.assertEqual(self.status(), "installed")
        self.assertEqual(self.status("--trust", "yaml-py"), "installed")

    def test_wrong_or_missing_distribution_is_not_installed(self):
        self.metadata.write_text("Metadata-Version: 2.1\nName: PyYAML\nVersion: 0.0.0\n")
        self.assertEqual(self.status(), "blocked")
        self.assertEqual(self.status("--trust", "yaml-py"), "missing")
        self.metadata.unlink()
        self.assertEqual(self.status("--trust", "yaml-py"), "missing")

    def test_missing_or_foreign_ownership_is_not_installed(self):
        self.marker.write_text("another-helper")
        self.assertEqual(self.status("--trust", "yaml-py"), "missing")
        self.marker.unlink()
        self.assertEqual(self.status("--trust", "yaml-py"), "missing")

    def test_missing_interpreter_is_not_installed(self):
        self.python.unlink()
        self.assertEqual(self.status("--trust", "yaml-py"), "missing")

    def test_modified_or_symlinked_wrapper_is_a_conflict(self):
        self.command.write_text("personal command\n")
        self.assertEqual(self.status("--trust", "yaml-py"), "command-conflict")
        self.command.unlink()
        self.command.symlink_to(self.python)
        self.assertEqual(self.status("--trust", "yaml-py"), "command-conflict")


if __name__ == "__main__":
    unittest.main()
