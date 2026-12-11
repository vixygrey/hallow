import contextlib
import io
import os
import sys
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
sys.dont_write_bytecode = True

import setup


class _TtyStream(io.StringIO):
    _tty = True

    def isatty(self):
        return self._tty

    def write(self, value):
        return super().write(value)


def temp_home():
    temporary = tempfile.TemporaryDirectory()
    home = Path(temporary.name)
    env = {
        "HOME": str(home),
        "XDG_CONFIG_HOME": str(home / ".config"),
        "XDG_DATA_HOME": str(home / ".local/share"),
    }
    return temporary, home, env


class PromptHelpers(unittest.TestCase):
    def test_profiles_default_is_base(self):
        profile_map = {"base": ["a"], "terminal": ["b"]}
        with patch("builtins.input", side_effect=[""]), contextlib.redirect_stdout(io.StringIO()):
            self.assertEqual(setup.ask_profiles(profile_map), ["base"])

    def test_profiles_accepts_numbers_names_and_all(self):
        profile_map = {"base": ["a"], "terminal": ["b"], "other": ["c"]}
        with (
            patch("builtins.input", side_effect=["2, other"]),
            contextlib.redirect_stdout(io.StringIO()),
        ):
            self.assertEqual(setup.ask_profiles(profile_map), ["terminal", "other"])
        with (
            patch("builtins.input", side_effect=["all"]),
            contextlib.redirect_stdout(io.StringIO()),
        ):
            self.assertEqual(setup.ask_profiles(profile_map), ["base", "terminal", "other"])

    def test_profiles_reprompts_on_unknown_choice(self):
        profile_map = {"base": ["a"], "terminal": ["b"]}
        output = io.StringIO()
        with patch("builtins.input", side_effect=["bogus", "terminal"]):
            with contextlib.redirect_stdout(output):
                self.assertEqual(setup.ask_profiles(profile_map), ["terminal"])
        self.assertIn("Unknown profile 'bogus'", output.getvalue())

    def test_yes_no_defaults_and_invalid_then_valid(self):
        with (
            patch("builtins.input", side_effect=["", ""]),
            contextlib.redirect_stdout(io.StringIO()),
        ):
            self.assertTrue(setup.ask_yes_no("q?", True))
            self.assertFalse(setup.ask_yes_no("q?", False))
        with (
            patch("builtins.input", side_effect=["maybe", "y"]),
            contextlib.redirect_stdout(io.StringIO()),
        ):
            self.assertTrue(setup.ask_yes_no("q?", False))


class InteractiveFlow(unittest.TestCase):
    def run_main(self, argv, answers):
        temporary, home, env = temp_home()
        self.addCleanup(temporary.cleanup)
        captured = io.StringIO()
        tty = _TtyStream()
        captured = tty
        with (
            patch.dict(os.environ, env, clear=False),
            patch("sys.stdin", tty),
            patch("sys.stdout", tty),
            patch("builtins.input", side_effect=answers),
        ):
            rc = setup.main(argv)
        return rc, home, captured.getvalue()

    def test_bare_run_declined_apply_changes_nothing(self):
        rc, home, output = self.run_main([], ["", "", "n"])
        self.assertIn("Available profiles", output)
        self.assertNotIn(".local/bin", str(home))
        self.assertFalse((home / ".config").exists())
        self.assertFalse((home / ".zshrc").exists())
        self.assertIn(rc, (0, 2))

    def test_bare_run_apps_only_declined_apply_changes_nothing(self):
        rc, home, output = self.run_main([], ["", "n", "n"])
        self.assertNotIn("CREATE .config", output)
        self.assertFalse((home / ".config").exists())
        self.assertFalse((home / ".zshrc").exists())
        self.assertIn(rc, (0, 2))

    def test_untrusted_third_party_blocks_and_never_applies(self):
        rc, home, output = self.run_main(
            ["--interactive", "--profile", "terminal"], ["y", "n", "n", "n"]
        )
        self.assertEqual(rc, 2)
        self.assertIn("Third-party source", output)
        self.assertFalse((home / ".local").exists())
        self.assertFalse((home / ".config").exists())

    def test_explicit_flags_skip_profile_prompt(self):
        rc, home, output = self.run_main(["--interactive", "--profile", "base"], ["n", "n"])
        self.assertNotIn("Available profiles", output)
        self.assertIn(rc, (0, 2))

    def test_bare_run_without_terminal_stays_non_interactive(self):
        temporary, home, env = temp_home()
        self.addCleanup(temporary.cleanup)
        non_tty = _TtyStream()
        non_tty._tty = False
        with (
            patch.dict(os.environ, env, clear=False),
            patch("sys.stdin", non_tty),
            patch("sys.stdout", non_tty),
            patch("builtins.input", side_effect=[""]),
        ):
            output = io.StringIO()
            with contextlib.redirect_stdout(output):
                rc = setup.main([])
        self.assertEqual(rc, 2)
        self.assertNotIn("Available profiles", output.getvalue())


if __name__ == "__main__":
    unittest.main()
