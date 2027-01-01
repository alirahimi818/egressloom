"""Test the distribution boundary without Rust, installed clients or network."""
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
from zipfile import ZipFile


class Bundle(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        self.scratch = self.root / "private"
        self.scratch.mkdir()
        binary = self.root / "release/examples/client"
        binary.parent.mkdir(parents=True)
        binary.write_bytes(b"synthetic executable")
        (binary.parent / "routes.json").write_text("not for distribution")
        subprocess.run([sys.executable, "-I", "-S", Path(__file__).with_name("build.py"),
                        self.root, "fixture"], check=True, capture_output=True)
        self.archive = self.root / "egressloom-check-fixture.pyz"

    def invoke(self, *args):
        return subprocess.run([sys.executable, "-I", "-S", self.archive, *args],
                              env=dict(PATH=str(self.root), TMPDIR=str(self.scratch)),
                              cwd=self.root, timeout=10, capture_output=True)

    def test_only_fixed_entry_points(self):
        with ZipFile(self.archive) as bundle:
            self.assertEqual(bundle.read("bin/client"), b"synthetic executable")
            self.assertFalse(any(name.endswith(".json") for name in bundle.namelist()))
        self.assertEqual(self.invoke("--help").returncode, 0)
        for option in ("--launch", "--ca", "--wrong-ca", "--repeat"):
            self.assertEqual(self.invoke("claude", option).returncode, 2)
        self.assertFalse(any(self.scratch.iterdir()))

    def test_missing_openssl_is_redacted_and_extraction_is_removed(self):
        result = self.invoke("codex")
        self.assertEqual(result.returncode, 1)
        self.assertEqual(json.loads(result.stdout),
                         dict(ok=False, protected=False, error="FileNotFoundError"))
        self.assertNotIn(str(self.root).encode(), result.stderr)
        self.assertFalse(any(self.scratch.iterdir()))


if __name__ == "__main__":
    unittest.main()
