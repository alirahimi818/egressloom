"""Independent destination and scope checks for the native Rust demo."""
import argparse
from http.client import HTTPSConnection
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
import time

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


def tool_stream(client, reply):
    # Keep the valid opening event; the next event requests a tool rather than text.
    opening, boundary, rest = reply.partition(b"\n\n")
    if not boundary:
        raise ValueError("missing opening event")
    if client == "claude":
        kind = "content_block_start"
        event = dict(type=kind, index=0, content_block=dict(
            type="tool_use", id="tool_1", name="fixture_only", input={}))
    elif client == "codex":
        kind = "response.output_item.added"
        event = dict(type=kind, output_index=0, item=dict(
            type="function_call", id="fc_1", call_id="call_1", name="fixture_only",
            arguments="{}", status="in_progress"))
    else:
        delta = dict(tool_calls=[dict(index=0, id="call_1", type="function",
                                      function=dict(name="fixture_only", arguments="{}"))])
        event = dict(id="chatcmpl-demo", model="sample", created=1,
                     object="chat.completion.chunk",
                     choices=[dict(index=0, delta=delta, finish_reason=None)])
        return opening + boundary + f"data: {json.dumps(event)}\n\n".encode() + rest
    return opening + boundary + f"event: {kind}\ndata: {json.dumps(event)}\n\n".encode() + rest


def health(port, trust):
    connection = HTTPSConnection("127.0.0.1", port, timeout=3,
                                 context=ssl.create_default_context(cafile=str(trust / "trusted.pem")))
    try:
        connection.request("HEAD", "/health")
        if connection.getresponse().status != 204:
            raise ValueError
    finally:
        connection.close()


def trial(binary, client, trust, scratch, phase="initial", home=None):
    handler, expected = ROUTES[client]
    wrong_ca = phase == "untrusted"

    failures = {"redirect": 307, "outage": 503, "ambiguous": 200,
                "disconnect": 200, "truncated": 200, "tool": 200, "protocol": 200}

    class Witness(handler):
        def send_stream(self, reply):
            if phase == "tool":
                reply = tool_stream(client, reply)
            if phase == "disconnect":
                # Close halfway through the advertised HTTP entity.
                return super().send_stream(reply[:len(reply) // 2], declared_length=len(reply))
            if phase == "truncated":
                # Correct HTTP length but no protocol-specific completion event.
                prefix, boundary, _ = reply.rstrip(b"\n").rpartition(b"\n\n")
                if not prefix or not boundary:
                    raise ValueError("missing event boundary")
                reply = prefix + boundary
            super().send_stream(reply)

        def do_POST(self):
            if self.path == "/unexpected":
                self.server.redirected = True
                self.send_error(403)
                return
            super().do_POST()

        def do_GET(self):
            self.server.redirected = True
            self.send_error(403)

        def do_HEAD(self):
            self.send_response(204 if self.path == "/health" else 404)
            self.end_headers()

        def send_response(self, code, message=None):
            if phase == "cancel" and code == 200 and not self.server.revoked:
                self.server.revoked = True
                self.server.owner.close()
                # Give the reader time to revoke display before replying.
                time.sleep(0.15)
            if code == 200 and phase in failures:
                self.server.injected += 1
                super().send_response(failures[phase], message)
                if phase == "redirect":
                    self.send_header("Location", "/unexpected")
                return
            super().send_response(code, message)

        def send_header(self, keyword, value):
            if phase == "protocol" and keyword.lower() == "content-type":
                value = "application/octet-stream"
            super().send_header(keyword, value)

        def end_headers(self):
            if phase == "ambiguous" and self.command == "POST":
                self.send_header("Content-Type", "application/json")
            super().end_headers()

    env = dict(PATH=os.pathsep.join([str(executable(client).parent), os.environ["PATH"]]),
               HOME=str(home or scratch), TMPDIR=str(scratch))
    if "EGRESSLOOM_SETTINGS" in os.environ:
        env["EGRESSLOOM_SETTINGS"] = str(Path(os.environ["EGRESSLOOM_SETTINGS"]).absolute())
    if phase == "disabled":
        # A known valid, disabled entry excludes all other clients too.
        disabled = trust / "disabled.json"
        disabled.write_text(json.dumps({"schema": 1, "routes": {"claude": {
            "enabled": False, "provider": "anthropic", "model": "claude-test", "timeout_seconds": 30
        }}}))
        env["EGRESSLOOM_SETTINGS"] = str(disabled)
    with Observer(("127.0.0.1", 0), Witness) as server:
        server.workspace = "egressloom-probe-"
        server.records = []
        server.injected = 0
        server.redirected = False
        nonce = secrets.token_hex(32)
        server.provider_key = "fixture-" + nonce
        context = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
        context.load_cert_chain(trust / "valid.pem", trust / "leaf.key")
        server.socket = context.wrap_socket(server.socket, server_side=True)
        worker = threading.Thread(target=server.serve_forever, args=(0.05,), daemon=True)
        worker.start()
        ca = trust / ("other.pem" if wrong_ca else "trusted.pem")
        try:
            health(server.server_port, trust)
            read_fd, write_fd = os.pipe()
            with os.fdopen(read_fd, "rb") as control, os.fdopen(write_fd, "wb", buffering=0) as owner:
                server.owner = owner
                server.revoked = False
                owner.write(nonce.encode("ascii") + b"\n")
                result = run_group([binary, "launch", client, "--port", str(server.server_port),
                                    "--ca", ca], env, scratch, stdin=control)
            health(server.server_port, trust)
        finally:
            server.shutdown()
            worker.join()
    routes = sorted(r.get("route", "responses") for r in server.records)
    clean = not any(scratch.iterdir())
    ok = (result.returncode == 0 and result.stdout == b"Synthetic display verified\n"
          and clean and server.rejected == 0 and routes == expected and all(r["valid"] for r in server.records))
    if phase == "disabled":
        ok = (result.returncode == 1 and not result.stdout and clean and not routes
              and not server.rejected and result.stderr == b"Synthetic launch stopped: route-disabled\n")
    if phase == "cancel":
        ok = (server.revoked and result.returncode == 1 and not result.stdout and clean
              and b"Synthetic launch stopped: cancelled" in result.stderr.splitlines()
              and bool(routes) and all(r["valid"] for r in server.records))
    if phase in failures:
        ok = (result.returncode == 1 and not result.stdout and clean
              and not server.redirected and not server.rejected
              and server.injected == len(routes) == 1
              and b"Synthetic launch stopped: upstream-failed" in result.stderr.splitlines()
              and all(r["valid"] for r in server.records))
    if wrong_ca:
        ok = (result.returncode == 1 and not result.stdout and clean
              and not routes and server.rejected == 1
              and b"Synthetic launch stopped: upstream-failed" in result.stderr.splitlines())
    print(json.dumps(dict(client=client, ok=ok, requests=len(routes), clean=clean,
                          wrong_ca=wrong_ca, phase=phase, rejected=server.rejected)), flush=True)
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
            def run(scratch, phase, home):
                return trial(args.binary.absolute(), args.client, trust, scratch, phase, home)

            failed_phase = verify(run, trust, args.client)
            print(json.dumps(dict(client=args.client, ok=failed_phase is None,
                                  failed_phase=failed_phase, protected=False)))
            return int(failed_phase is not None)
        failed = False
        for _ in range(args.repeat):
            with tempfile.TemporaryDirectory(dir=trust) as scratch:
                failed |= not trial(args.binary.absolute(), args.client, trust,
                                    Path(scratch), "untrusted" if args.wrong_ca else "initial")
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
