"""Rehearse both HTTPS probes outside the checkout with disposable profiles."""
import argparse
import json
import os
from pathlib import Path
import shutil
import signal
import subprocess
import sys
import tempfile

from discovery import executable


def run_group(argv, env, home, *, stdin=subprocess.DEVNULL):
    # The fixture, bridge and CLI share a new process group. On interruption
    # do not leave a listener or worker holding a disposable home open.
    with subprocess.Popen(argv, env=env, cwd=home, start_new_session=True,
                          stdin=stdin,
                          stdout=subprocess.PIPE,
                          stderr=subprocess.PIPE if stdin != subprocess.DEVNULL else subprocess.DEVNULL) as child:
        try:
            stdout, errors = child.communicate(timeout=60)
        except (KeyboardInterrupt, subprocess.TimeoutExpired):
            try:
                os.killpg(child.pid, signal.SIGKILL)
            except ProcessLookupError:
                pass
            child.wait()
            raise
        return subprocess.CompletedProcess(argv, child.returncode, stdout, errors)


def rehearse(name, root, doctor=None):
    home = root / name
    home.mkdir()
    probe = root / "project/evaluation/client" / (name + ".py")
    env = dict(PATH=os.pathsep.join([str(executable(name).parent), os.environ["PATH"]]),
               HOME=str(home), TMPDIR=str(home), PYTHONDONTWRITEBYTECODE="1")
    expected = None
    if doctor:
        preflight = run_group([doctor, name], env, home)
        check = json.loads(preflight.stdout)
        if preflight.returncode != 0:
            return dict(client=name, ok=False, error=check["probe"]["status"])
        expected = check["probe"]["version"]
    result = run_group([sys.executable, probe, "--tls"], env, home)
    record = json.loads(result.stdout)
    count = len(record.get("requests", []))
    ok = (result.returncode == 0 and record["ok"] and record["client"] == name
          and (expected is None or expected == record["version"])
          and record["upstream"] == "https" and record["restored"]
          and count == (1 if name == "codex" else 2))
    return dict(client=name, version=record["version"], ok=ok, requests=count,
                restored=record.get("restored", False), upstream=record["upstream"],
                error=record.get("error"))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("bridge", type=Path)
    parser.add_argument("--client", choices=("codex", "opencode"))
    parser.add_argument("--doctor", type=Path)
    args = parser.parse_args()
    if args.client and not args.doctor:
        parser.error("--client requires --doctor")
    clients = [args.client] if args.client else ["codex", "opencode"]
    doctor = args.doctor.absolute() if args.doctor else None
    if args.client:
        print(f"{args.client}: synthetic loopback only; temporary profile and CA; "
              "no personal settings or live protection. Ctrl-C cancels.", file=sys.stderr, flush=True)
    failed = False
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        probes = root / "project/evaluation/client"
        probes.mkdir(parents=True)
        for module in ("codex", "opencode", "session", "certificates", "discovery"):
            shutil.copy(Path(__file__).with_name(module + ".py"), probes)
        bridge = root / "project/target/debug/examples/client"
        bridge.parent.mkdir(parents=True)
        shutil.copy(args.bridge, bridge)
        for name in clients:
            try:
                report = rehearse(name, root, doctor)
            except (OSError, ValueError, subprocess.SubprocessError) as error:
                report = dict(client=name, ok=False, error=type(error).__name__)
            print(json.dumps(report), flush=True)
            failed |= not report["ok"]
    return int(failed)


if __name__ == "__main__":
    try:
        sys.exit(main())
    except KeyboardInterrupt:
        sys.exit(130)
