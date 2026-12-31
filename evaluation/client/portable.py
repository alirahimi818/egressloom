"""Rehearse both HTTPS probes outside the checkout with disposable profiles."""
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

from discovery import executable


def rehearse(name, root):
    home = root / name
    home.mkdir()
    probe = root / "project/evaluation/client" / (name + ".py")
    env = dict(PATH=os.pathsep.join([str(executable(name).parent), os.environ["PATH"]]),
               HOME=str(home), PYTHONDONTWRITEBYTECODE="1")
    result = subprocess.run([sys.executable, probe, "--tls"], env=env, cwd=home,
                            capture_output=True, timeout=60)
    record = json.loads(result.stdout)
    count = len(record.get("requests", []))
    ok = (result.returncode == 0 and record["ok"] and record["client"] == name
          and record["upstream"] == "https" and record["restored"]
          and count == (1 if name == "codex" else 2))
    return dict(client=name, version=record["version"], ok=ok, requests=count,
                restored=record.get("restored", False), upstream=record["upstream"],
                error=record.get("error"))


def main():
    failed = False
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        probes = root / "project/evaluation/client"
        probes.mkdir(parents=True)
        for module in ("codex", "opencode", "session", "certificates", "discovery"):
            shutil.copy(Path(__file__).with_name(module + ".py"), probes)
        bridge = root / "project/target/debug/examples/client"
        bridge.parent.mkdir(parents=True)
        shutil.copy(Path(sys.argv[1]), bridge)
        for name in ("codex", "opencode"):
            try:
                report = rehearse(name, root)
            except (OSError, ValueError, subprocess.SubprocessError) as error:
                report = dict(client=name, ok=False, error=type(error).__name__)
            print(json.dumps(report), flush=True)
            failed |= not report["ok"]
    return int(failed)


if __name__ == "__main__":
    sys.exit(main())
