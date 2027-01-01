"""CLI rehearsal controls without clients, accounts or network access."""
import json
import os
from pathlib import Path
import shutil
import signal
import subprocess
import sys
import tempfile
import time
import unittest


class Rehearsal(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        directory = self.root / "project/evaluation/client"
        directory.mkdir(parents=True)
        for source in Path(__file__).parent.glob("*.py"):
            shutil.copy(source, directory)
        self.scratch = self.root / "scratch"
        self.scratch.mkdir()
        self.env = dict(PATH=str(self.root), TMPDIR=str(self.scratch))
        self.doctor = self.root / "doctor"
        client = self.root / "codex"
        client.write_text("#!/bin/sh\nexit 1\n")
        client.chmod(0o700)
        self.argv = [sys.executable, directory / "portable.py", client,
                     "--doctor", self.doctor, "--client", "codex"]

    def test_native_missing_dependency_has_no_path_or_traceback(self):
        # The isolated PATH has no openssl. A setup failure is not a TLS denial.
        native = Path(self.argv[1]).with_name("native.py")
        result = subprocess.run([sys.executable, native, self.root / "private", "codex",
                                 "--wrong-ca"], env=self.env, capture_output=True, timeout=10)
        self.assertEqual(result.returncode, 1)
        self.assertEqual(json.loads(result.stdout), {"ok": False, "error": "FileNotFoundError"})
        self.assertNotIn(str(self.root).encode(), result.stderr)
        self.assertNotIn(b"Traceback", result.stderr)
        self.assertEqual(list(self.scratch.iterdir()), [])

    def test_incompatible_client_never_starts_route(self):
        self.doctor.write_text("""#!/bin/sh
echo '{"probe":{"status":"unsupported-version"}}'
exit 1
""")
        self.doctor.chmod(0o700)
        result = subprocess.run(self.argv, env=self.env, capture_output=True, timeout=10)
        self.assertEqual(result.returncode, 1)
        self.assertEqual(json.loads(result.stdout), dict(client="codex", ok=False,
                                                         error="unsupported-version"))
        self.assertEqual(list(self.scratch.iterdir()), [])

    def test_interrupt_stops_probe_and_cleans_profile(self):
        self.doctor.write_text('''#!/bin/sh
echo $$ > "${0%/*}/ready"
exec /bin/sleep 30
''')
        self.doctor.chmod(0o700)
        ready = self.root / "ready"
        with subprocess.Popen(self.argv, env=self.env, stdout=subprocess.PIPE,
                              stderr=subprocess.PIPE) as runner:
            try:
                deadline = time.monotonic() + 5
                while not (ready.exists() and ready.stat().st_size):
                    self.assertLess(time.monotonic(), deadline)
                    time.sleep(0.01)
                runner.send_signal(signal.SIGINT)
                stdout, _ = runner.communicate(timeout=5)
                self.assertEqual(runner.returncode, 130)
                self.assertEqual(stdout, b"")
                with self.assertRaises(ProcessLookupError):
                    os.kill(int(ready.read_text()), 0)
                self.assertEqual(list(self.scratch.iterdir()), [])
            finally:
                if runner.poll() is None:
                    runner.kill()


if __name__ == "__main__":
    unittest.main()
