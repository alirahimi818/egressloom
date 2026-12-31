"""Cancel isolated CLI sessions after masked dispatch but before provider reply."""
import argparse
from concurrent.futures import ThreadPoolExecutor
import json
import os
from pathlib import Path
import signal
import subprocess
import tempfile
import threading
import uuid
from http.server import ThreadingHTTPServer

import codex
import opencode
from session import revoke, supervised


class HoldMain(opencode.Destination):
    def inspect(self, body, record):
        reply = super().inspect(body, record)
        if record["route"] == "main":
            hold(self.server)
        return reply


class HoldResponses(codex.Destination):
    def respond(self, body, reply, record):
        record["route"] = "main"
        hold(self.server)
        super().respond(body, reply, record)


def hold(server):
    server.started.set()
    if not server.resume.wait(2):
        server.expired = True


def stop_group(process, sig):
    try:
        os.killpg(process.pid, sig)
    except ProcessLookupError:
        pass


def cancel(client, server, home):
    flags = ["--codex"] if client is codex else []
    with supervised(home, server.server_port, flags) as (bridge, port):
        argv, cwd, env = client.command(home, port)
        with subprocess.Popen(argv, cwd=cwd, env=env, start_new_session=True,
                              stdout=subprocess.PIPE, stderr=subprocess.PIPE) as cli:
            try:
                if not server.started.wait(20) or cli.poll() is not None:
                    raise TimeoutError("no live client at dispatch")
                revoke(bridge)
                stop_group(cli, signal.SIGINT)
                server.resume.set()
                stdout, _ = cli.communicate(timeout=6)
                status = cli.returncode
            finally:
                server.resume.set()
                if cli.poll() is None:
                    stop_group(cli, signal.SIGKILL)
                    cli.wait()
        bridge.wait(timeout=5)
        suppressed = bridge.stderr.read().splitlines() == [b"fixture rejected: 499"]
    return dict(client_exit=status, empty=not stdout.strip(), suppressed=suppressed, stopped=True)


def trial(name):
    client, handler = (codex, HoldResponses) if name == "codex" else (opencode, HoldMain)
    record = dict(client=name, id=uuid.uuid4().hex, ok=False)
    try:
        with tempfile.TemporaryDirectory() as tmp, ThreadingHTTPServer((opencode.HOST, 0), handler) as server:
            home = Path(tmp).resolve()
            server.workspace = home.name
            server.started, server.resume = threading.Event(), threading.Event()
            server.records, server.expired = [], False
            worker = threading.Thread(target=server.serve_forever, args=(0.05,), daemon=True)
            worker.start()
            try:
                record.update(cancel(client, server, home))
            finally:
                server.shutdown()
                worker.join()
            roles = [r.get("route") for r in server.records]
            record.update(requests=len(roles), masked=all(r["valid"] for r in server.records),
                          single_main=roles.count("main") == 1 and roles.count("title") <= 1,
                          timely=not server.expired)
        record["removed"] = not home.exists()
        record["ok"] = record["client_exit"] != 0 and all(record[k] for k in (
            "empty", "suppressed", "stopped", "masked", "single_main", "timely", "removed"))
    except (OSError, ValueError, subprocess.SubprocessError) as error:
        record["error"] = type(error).__name__
    return record


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--repeat", type=int, default=1)
    args = parser.parse_args()
    if args.repeat < 1:
        parser.error("--repeat must be positive")
    failed = False
    with ThreadPoolExecutor(max_workers=3) as pool:
        for record in pool.map(trial, ["codex", "opencode"] * args.repeat):
            print(json.dumps(record), flush=True)
            failed |= not record["ok"]
    raise SystemExit(int(failed))
