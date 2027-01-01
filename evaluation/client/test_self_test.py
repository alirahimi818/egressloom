"""Failure injection for the local route rehearsal, without client installs."""
from pathlib import Path
import tempfile
import unittest

from self_test import CONFIG, verify


class Sequence(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)

    def test_order_and_stop_at_first_failure(self):
        phases = ["initial", "disabled", "untrusted", "redirect", "outage",
                  "ambiguous", "tool", "protocol", "disconnect", "truncated", "cancel", "recovery"]
        for index, expected in enumerate([*phases, None]):
            calls = []

            def run(scratch, phase, home):
                self.assertTrue((home / CONFIG["claude"]).is_file())
                self.assertFalse(any(scratch.iterdir()))
                self.assertNotEqual(home, scratch)
                calls.append(phase)
                return len(calls) != index + 1

            self.assertEqual(verify(run, self.root, "claude"), expected)
            self.assertEqual(calls, phases[:index + 1])
            self.assertFalse(any(self.root.iterdir()))

    def test_settings_changes_fail_even_if_route_passed(self):
        for client, relative in CONFIG.items():
            def overwrite(scratch, phase, home):
                (home / relative).write_bytes(b"edited")
                return True

            self.assertEqual(verify(overwrite, self.root, client), "parent-settings")
            self.assertFalse(any(self.root.iterdir()))

    def test_interruption_removes_both_homes(self):
        def stop(scratch, phase, home):
            (scratch / "unfinished").touch()
            raise KeyboardInterrupt

        with self.assertRaises(KeyboardInterrupt):
            verify(stop, self.root, "codex")
        self.assertFalse(any(self.root.iterdir()))


if __name__ == "__main__":
    unittest.main()
