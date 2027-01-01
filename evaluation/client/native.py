"""Independent destination and scope checks for the native Rust demo."""
import argparse
from http.server import ThreadingHTTPServer
import json
import os
from pathlib import Path
import secrets
import ssl
import subprocess
import sys
import tempfile
import threading

import claude
import codex
import opencode
from self_test import verify
from certificates import certificates
from discovery import executable
from portable import run_group


class Observer(ThreadingHTTPServer):
    rejected = 0

    def get_request(self):
        try:
            return super().get_request()
        except ssl.SSLError:
            self.rejected += 1
            raise


class ChatSink(opencode.Destination):
    def inspect(self, body, record):
        if self.server.workspace in json.dumps(body):
            raise ValueError
        return super().inspect(body, record)


ROUTES = {
    "claude": (claude.Destination, ["messages"]),
    "codex": (codex.Destination, ["responses"]),
    "opencode": (ChatSink, ["main", "title"]),
}


def trial(binary, client, trust, scratch, wrong_ca=False, home=None):
    handler, expected = ROUTES[client]
    env = dict(PATH=os.pathsep.join([str(executable(client).parent), os.environ["PATH"]]),
               HOME=str(home or scratch), TMPDIR=str(scratch))
    if "EGRESSLOOM_SETTINGS" in os.environ:
        env["EGRESSLOOM_SETTINGS"] = str(Path(os.environ["EGRESSLOOM_SETTINGS"]).absolute())
    with Observer(("127.0.0.1", 0), handler) as server:
        server.workspace = "egressloom-probe-"
        server.records = []
        nonce = secrets.token_hex(32)
        server.provider_key = "fixture-" + nonce
        context = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
        context.load_cert_chain(trust / "valid.pem", trust / "leaf.key")
        server.socket = context.wrap_socket(server.socket, server_side=True)
        worker = threading.Thread(target=server.serve_forever, args=(0.05,), daemon=True)
        worker.start()
        ca = trust / ("other.pem" if wrong_ca else "trusted.pem")
        try:
            result = run_group([binary, str(server.server_port), "--launch", client,
                                "--ca", ca], env, scratch, stdin=nonce.encode("ascii"))
        finally:
            server.shutdown()
            worker.join()
    routes = sorted(r.get("route", "responses") for r in server.records)
    clean = not any(scratch.iterdir())
    ok = (result.returncode == 0 and result.stdout == b"Synthetic display verified\n"
          and clean and server.rejected == 0 and routes == expected and all(r["valid"] for r in server.records))
    if wrong_ca:
        ok = (result.returncode == 1 and not result.stdout and clean
              and not routes and server.rejected > 0)
    print(json.dumps(dict(client=client, ok=ok, requests=len(routes), clean=clean,
                          wrong_ca=wrong_ca, rejected=server.rejected)), flush=True)
    return ok


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("client", choices=tuple(ROUTES))
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--wrong-ca", action="store_true")
    mode.add_argument("--self-test", action="store_true")
    parser.add_argument("--repeat", type=int, default=1)
    args = parser.parse_args()
    if args.self_test and args.repeat != 1:
        parser.error("--self-test runs one complete sequence")
    if not 1 <= args.repeat <= 1000:
        parser.error("--repeat must be between 1 and 1000")
    print(f"{args.client}: disposable profile, local synthetic TLS only. Ctrl-C cancels.",
          file=sys.stderr, flush=True)
    with tempfile.TemporaryDirectory() as tmp:
        trust = Path(tmp).resolve()
        certificates(trust)
        if args.self_test:
            def run(scratch, wrong_ca, home):
                return trial(args.binary.absolute(), args.client, trust, scratch, wrong_ca, home)

            failed_phase = verify(run, trust, args.client)
            print(json.dumps(dict(client=args.client, ok=failed_phase is None,
                                  failed_phase=failed_phase, protected=False)))
            return int(failed_phase is not None)
        failed = False
        for _ in range(args.repeat):
            with tempfile.TemporaryDirectory(dir=trust) as scratch:
                failed |= not trial(args.binary.absolute(), args.client, trust,
                                    Path(scratch), args.wrong_ca)
        return int(failed)


if __name__ == "__main__":
    try:
        sys.exit(main())
    except KeyboardInterrupt:
        sys.exit(130)
    except (OSError, ValueError, subprocess.SubprocessError) as error:
        # Never echo command arguments, child diagnostics or host paths.
        print(json.dumps(dict(ok=False, error=type(error).__name__)))
        sys.exit(1)
