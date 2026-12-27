"""Loopback-only OpenCode acceptance probe with isolated synthetic configuration."""
import argparse
import ssl
from functools import partial
from certificates import certificates
from concurrent.futures import ThreadPoolExecutor
import platform
import time
import uuid
import json
import os
from pathlib import Path
import re
import select
import shutil
import subprocess
import tempfile
import threading
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

ROOT = Path(__file__).resolve().parents[2]
BINARY = ROOT.parent / ".egressloom-local/.lab/node_modules/.bin/opencode"
HOST = "127.0.0.1"
PROMPT = "Check qa@example.invalid and B-AB 1234"


def invoke(home, port, *, prompt=PROMPT, grep=False):
    config = dict(provider={"lab": dict(npm="@ai-sdk/openai-compatible", name="Lab",
                  options=dict(baseURL=f"http://{HOST}:{port}/v1", apiKey="synthetic"),
                  models={"sample": dict(name="Sample")})},
                  permission={"*": "deny"}, enabled_providers=["lab"])
    work = Path(home) / "work" if grep else Path(home)
    if grep:
        work.mkdir()
        (work / "fixture.txt").write_text("vehicle=B-AB 1234")
        config["permission"]["grep"] = "allow"
    env = dict(PATH=os.environ["PATH"], HOME=home, OPENCODE_CONFIG_CONTENT=json.dumps(config),
               OPENCODE_DISABLE_AUTOUPDATE="true", OPENCODE_DISABLE_MODELS_FETCH="true",
               HTTP_PROXY="http://127.0.0.1:1", HTTPS_PROXY="http://127.0.0.1:1",
               NO_PROXY="localhost,127.0.0.1")
    binary = BINARY if BINARY.is_file() else shutil.which("opencode")
    return subprocess.run([binary, "run", "--pure", "-m", "lab/sample", prompt],
                          cwd=work, env=env, capture_output=True, timeout=20)


def events(first, second):
    def event(delta, finish=None):
        value = dict(id="chatcmpl-demo", model="sample", created=1,
                     object="chat.completion.chunk",
                     choices=[dict(index=0, delta=delta, finish_reason=finish)])
        return ("data: " + json.dumps(value) + "\n\n").encode()

    pieces = ["OK " + first[:3], first[3:-1], first[-1:] + " / " + second[:10],
              second[10:] + "!"]
    return (event({"role": "assistant"}) +
            b"".join(event({"content": piece}) for piece in pieces) +
            event({}, "stop") + b"data: [DONE]\n\n")


class Destination(BaseHTTPRequestHandler):
    timeout = 3

    def log_message(self, *_):
        pass

    def do_POST(self):
        record = {"valid": False}
        self.server.records.append(record)
        try:
            length = int(self.headers["Content-Length"])
            if not 0 < length <= 65536:
                raise ValueError
            raw = self.rfile.read(length)
            body = json.loads(raw.decode())
            if not (self.path == "/v1/chat/completions"
                    and self.headers.get_all("Authorization") == ["Bearer synthetic"]
                    and len(raw) == length):
                raise ValueError
            record["body_bytes"] = len(raw)
            reply = self.inspect(body, record)
            record["valid"] = True
        except (ValueError, KeyError, TypeError, IndexError):
            self.send_error(400)
            return
        self.send_response(200)
        self.send_header("Content-Type", "text/event-stream")
        self.send_header("Content-Length", str(len(reply)))
        self.send_header("Connection", "close")
        self.end_headers()
        self.wfile.write(reply)


    def inspect(self, body, record):
        messages = body["messages"]
        title = len(messages) == 3
        roles = ["system", "user", "user"] if title else ["system", "user"]
        safe = json.dumps(body, ensure_ascii=False)
        token = r"(\[EL_[0-9a-f]{32}\])"
        match = re.fullmatch(f'"Check {token} and {token}"', messages[-1]["content"])
        record["route"] = "title" if title else "main"
        if not ("qa@example.invalid" not in safe
                and "B-AB 1234" not in safe and match and match[1] != match[2]
                and body == dict(model="sample", max_tokens=32000, stream=True,
                                 stream_options={"include_usage": True}, messages=messages)
                and [m["role"] for m in messages] == roles
                and all(set(m) == {"role", "content"} and isinstance(m["content"], str)
                        for m in messages)
                and (not title or messages[1]["content"] == "Generate a title for this conversation:\n")):
            raise ValueError
        return events(*match.groups())


def run(handler=Destination, prompt=PROMPT, grep=False, trust=None):
    flags = ["--grep"] if grep else []
    with tempfile.TemporaryDirectory() as home, ThreadingHTTPServer((HOST, 0), handler) as server:
        if trust is not None:
            context = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
            context.load_cert_chain(trust / "valid.pem", trust / "leaf.key")
            server.socket = context.wrap_socket(server.socket, server_side=True)
            flags.extend(["--ca", trust / "trusted.pem"])
        server.records = []
        server.home = Path(home).resolve()
        thread = threading.Thread(target=server.serve_forever, kwargs={"poll_interval": 0.05}, daemon=True)
        thread.start()
        try:
            with subprocess.Popen([ROOT / "target/debug/examples/client", str(server.server_port), *flags],
                                  stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, cwd=home) as bridge:
                try:
                    if not select.select([bridge.stdout], [], [], 5)[0]:
                        raise TimeoutError
                    port = int(bridge.stdout.readline(16))
                    if not 0 < port < 65536 or port == server.server_port:
                        raise ValueError
                    result = invoke(home, port, prompt=prompt, grep=grep)
                finally:
                    bridge.terminate()
                    try:
                        bridge.wait(timeout=2)
                    except subprocess.TimeoutExpired:
                        bridge.kill()
        finally:
            server.shutdown()
            thread.join()
    records = server.records
    routes = sorted(r.get("route", "invalid") for r in records)
    restored = result.stdout.strip() == b"OK qa@example.invalid / B-AB 1234!"
    expected = ["main", "title", "tool"] if grep else ["main", "title"]
    ok = (result.returncode == 0 and restored and routes == expected
          and all(r["valid"] for r in records))
    return dict(ok=ok, exit_code=result.returncode, restored=restored, requests=records)


def trial(_, *, handler=Destination, prompt=PROMPT, grep=False, trust=None):
    start = time.monotonic()
    try:
        record = run(handler, prompt, grep, trust)
    except (OSError, ValueError, subprocess.SubprocessError) as error:
        record = dict(ok=False, error=type(error).__name__)
    package = BINARY.resolve().parents[1] / "package.json"
    version = json.loads(package.read_text())["version"] if BINARY.is_file() else "PATH"
    return dict(record, id=uuid.uuid4().hex, client="opencode", version=version,
                upstream="https" if trust else "http", host=platform.platform(), model="sample", login="synthetic", adapter="chat-sse/1",
                policy="base-email+de-plate/mask", input_bytes=len(prompt.encode()),
                expected=("masked title, main and grep result, restored display" if grep
                          else "two masked requests and restored display"),
                duration_ms=round((time.monotonic() - start) * 1000, 2))


def main(probe=trial, description=__doc__):
    parser = argparse.ArgumentParser(description=description)
    parser.add_argument("--repeat", type=int, default=1)
    parser.add_argument("--tls", action="store_true", help="Verify provider-side TLS using an ephemeral CA")
    args = parser.parse_args()
    if args.repeat < 1:
        parser.error("--repeat must be positive")
    failed = False
    with tempfile.TemporaryDirectory() as tmp, ThreadPoolExecutor(max_workers=3) as pool:
        if args.tls:
            trust = Path(tmp)
            certificates(trust)
            probe = partial(probe, trust=trust)
        for record in pool.map(probe, range(args.repeat)):
            print(json.dumps(record), flush=True)
            failed |= not record["ok"]
    raise SystemExit(int(failed))


if __name__ == "__main__":
    main()
