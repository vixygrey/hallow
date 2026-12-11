import contextlib
import io
import os
from pathlib import Path
import subprocess
import sys
import tempfile
from types import SimpleNamespace
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
sys.dont_write_bytecode = True

import setup
from safe_files import SafetyError


class PnpmSetup(unittest.TestCase):
    def setUp(self):
        temporary = tempfile.TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        # macOS puts temp dirs under /var, a symlink to /private/var; resolve it so
        # paths built here match the resolved paths shutil.which returns.
        root = Path(temporary.name).resolve()
        self.home = root / "home"
        self.home.mkdir()
        self.bin = root / "bin"
        self.bin.mkdir()
        environment = patch.dict(
            os.environ, {"HOME": str(self.home), "PATH": str(self.bin)}, clear=True
        )
        environment.start()
        self.addCleanup(environment.stop)
        self.packages = root / "pacman-packages"
        self.packages.write_text("")
        self.calls = root / "calls"
        self.calls.write_text("")
        self.pnpm_source = root / "pnpm-executable"
        self.install_fake(
            "pacman",
            f"""import pathlib, sys
packages = pathlib.Path({str(self.packages)!r})
pnpm_binary = pathlib.Path({str(self.bin / "pnpm")!r})
pnpm_source = pathlib.Path({str(self.pnpm_source)!r})
calls = pathlib.Path({str(self.calls)!r})
args = sys.argv[1:]
if args == ['-Qq']:
    print(packages.read_text(), end='')
elif args == ['-S', '--needed', 'pnpm']:
    calls.write_text(calls.read_text() + 'pacman pnpm\\n')
    packages.write_text('pnpm\\n')
    if not pnpm_binary.exists():
        pnpm_binary.write_bytes(pnpm_source.read_bytes())
        pnpm_binary.chmod(0o755)
else:
    sys.exit(2)
""",
        )
        self.install_fake(
            "sudo",
            """import os, sys
os.execvp(sys.argv[1], sys.argv[1:])
""",
        )
        self.install_fake(
            "pnpm",
            f"""import json, os, pathlib, sys
home = pathlib.Path(os.environ['PNPM_HOME'])
packages = pathlib.Path({str(self.packages)!r})
calls = pathlib.Path({str(self.calls)!r})
args = sys.argv[1:]
if args == ['list', '--global', '--depth', '0', '--json']:
    version = home.joinpath('installed-version')
    print(json.dumps([{{'name': 'global', 'dependencies': (
        {{'prettier': {{'version': version.read_text()}}}} if version.is_file() else {{}}
    )}}]))
elif args == ['add', '--global', 'prettier@3.9.10']:
    if 'pnpm' not in packages.read_text().splitlines():
        sys.exit('pnpm pacman prerequisite is not installed')
    home.mkdir(parents=True, exist_ok=True)
    home.joinpath('installed-version').write_text('3.9.10')
    binary = home / 'bin/prettier'
    binary.parent.mkdir(parents=True, exist_ok=True)
    binary.write_text('#!{sys.executable}\\nimport sys\\nprint("3.9.10")\\n')
    binary.chmod(0o755)
    calls.write_text(calls.read_text() + 'pnpm prettier@3.9.10\\n')
else:
    sys.exit(2)
""",
        )
        self.pnpm_source.write_bytes((self.bin / "pnpm").read_bytes())
        self.entry = {
            "id": "prettier",
            "name": "Prettier",
            "method": "pnpm",
            "package": "prettier",
            "command": "prettier",
            "version": "3.9.10",
            "source": "https://prettier.io/",
            "notes": "Pinned formatter",
            "third_party": True,
        }

    def install_fake(self, name, body):
        path = self.bin / name
        path.write_text(f"#!{sys.executable}\n{body}")
        path.chmod(0o755)

    def application(self, trust=()):
        app = setup.Setup(
            SimpleNamespace(replace=[], trust=list(trust), profile=[], apps_only=True, quiet=True)
        )
        app.selected = [self.entry]
        return app

    def preview(self, app):
        with contextlib.redirect_stdout(io.StringIO()):
            app.plan()
        return setup.action_records(app)

    def snapshot(self):
        return {
            str(path.relative_to(self.home)): (path.read_bytes(), path.stat().st_mtime_ns)
            for path in self.home.rglob("*")
            if path.is_file()
        }

    def test_prettier_only_preview_plans_pacman_even_with_pnpm_binary_and_keeps_home_read_only(
        self,
    ):
        app = self.application(trust=["prettier"])
        before = self.snapshot()
        actions = self.preview(app)
        self.assertEqual(
            actions,
            [
                {"kind": "dependency", "value": "pnpm"},
                {
                    "kind": "app",
                    "id": "prettier",
                    "method": "pnpm",
                    "package": "prettier",
                    "source": "https://prettier.io/",
                    "version": "3.9.10",
                },
            ],
        )
        self.assertEqual(app.blocks, [])
        self.assertEqual(self.snapshot(), before)
        self.assertEqual(self.calls.read_text(), "")

    def test_installed_pacman_pnpm_skips_prerequisite(self):
        self.packages.write_text("pnpm\n")
        app = self.application(trust=["prettier"])
        self.assertEqual([action["kind"] for action in self.preview(app)], ["app"])
        self.assertEqual(app.blocks, [])

    def test_source_approval_is_independent_from_pnpm_prerequisite(self):
        app = self.application()
        actions = self.preview(app)
        self.assertEqual(actions[0], {"kind": "dependency", "value": "pnpm"})
        self.assertEqual(
            app.blocks,
            ["prettier: review https://prettier.io/ and explicitly --trust prettier"],
        )
        with self.assertRaises(SafetyError):
            with contextlib.redirect_stdout(io.StringIO()):
                app.apply()
        self.assertEqual(self.calls.read_text(), "")
        self.assertEqual(
            list(self.home.rglob("lock")),
            [self.home / ".local/state/hallow/lock"],
        )

    def test_missing_pnpm_binary_is_installed_by_planned_prerequisite(self):
        (self.bin / "pnpm").unlink()
        app = self.application(trust=["prettier"])
        self.assertEqual(self.preview(app)[0], {"kind": "dependency", "value": "pnpm"})
        self.assertEqual(app.blocks, [])
        with contextlib.redirect_stdout(io.StringIO()):
            app.apply()
        self.assertEqual(
            self.calls.read_text().splitlines(), ["pacman pnpm", "pnpm prettier@3.9.10"]
        )
        self.assertEqual(self.application().app_status(self.entry)["state"], "installed")

    def test_unmanaged_pnpm_command_is_not_replaced(self):
        command = self.home / ".local/share/hallow/pnpm/bin/prettier"
        command.parent.mkdir(parents=True)
        command.write_text("my command")
        app = self.application(trust=["prettier"])
        self.preview(app)
        self.assertTrue(
            any("unmanaged pnpm command path conflicts" in block for block in app.blocks)
        )
        self.assertEqual(command.read_text(), "my command")
        self.assertEqual(self.calls.read_text(), "")
        self.assertEqual(app.app_status(self.entry)["state"], "command-conflict")

    def test_apply_installs_pinned_cli_in_user_owned_path_and_status_checks_version(self):
        app = self.application(trust=["prettier"])
        with contextlib.redirect_stdout(io.StringIO()):
            app.apply()
        self.assertEqual(
            self.calls.read_text().splitlines(), ["pacman pnpm", "pnpm prettier@3.9.10"]
        )
        self.assertEqual(app.app_status(self.entry)["state"], "installed")
        self.assertEqual(
            subprocess.run(
                ["prettier", "--version"], env=app.env, capture_output=True, text=True, check=False
            ).stdout.strip(),
            "3.9.10",
        )
        command = self.home / ".local/share/hallow/pnpm/bin/prettier"
        self.assertEqual(app.executable("prettier"), str(command))
        self.assertEqual(self.preview(self.application(trust=["prettier"])), [])
        (command.parent.parent / "installed-version").write_text("0.0.1")
        self.assertEqual(
            self.application(trust=["prettier"]).app_status(self.entry)["state"], "missing"
        )
        self.assertEqual(self.preview(self.application(trust=["prettier"]))[0]["kind"], "app")


if __name__ == "__main__":
    unittest.main()
