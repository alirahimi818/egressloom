"""Codex CLI isolated Responses probe; synthetic loopback traffic only."""
import hashlib
import json
import os
from pathlib import Path
import platform
import re
from session import supervised
from discovery import executable, version
import ssl
import subprocess
import tempfile
import threading
import time
import uuid
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

from opencode import main

ROOT = Path(__file__).resolve().parents[2]
HOST = "127.0.0.1"
PROMPT = "qa@example.invalid / B-AB 1234"


def command(home, port, *, retries=0):
    home = Path(home)
    env = dict(PATH=os.environ["PATH"], HOME=str(home), CODEX_HOME=str(home),
               HTTP_PROXY="http://127.0.0.1:1", HTTPS_PROXY="http://127.0.0.1:1",
               NO_PROXY="localhost,127.0.0.1")
    (home / "config.toml").write_text(f'''model_provider = "lab"
model = "gpt-5"
[model_providers.lab]
name = "lab"
base_url = "http://127.0.0.1:{port}/v1"
wire_api = "responses"
request_max_retries = {retries}
stream_max_retries = 0
''')
    argv = [executable("codex"), "exec", "--ephemeral", "--skip-git-repo-check",
            "--sandbox", "read-only", PROMPT]
    return argv, home, env


def invoke(home, port, *, retries=0):
    argv, cwd, env = command(home, port, retries=retries)
    return subprocess.run(argv, env=env, cwd=cwd, capture_output=True, timeout=25)


# Canonical tool declaration digest from a direct, isolated Codex 0.180.0 request.
TOOLS = "7da74a28ec05268ef8026569443baea7daad52fd1795dd28fbb2c59f1cb6eeed"


def events(first, second):
    def event(kind, **fields):
        data = json.dumps(dict(type=kind, **fields))
        return f"event: {kind}\ndata: {data}\n\n".encode()

    item = dict(type="message", id="msg_1", role="assistant", content=[], status="in_progress")
    response = dict(id="resp_1", object="response", status="in_progress", output=[])
    yield event("response.created", response=response)
    yield event("response.output_item.added", output_index=0, item=item)
    for delta in [first[:3], first[3:] + " / " + second[:9], second[9:]]:
        yield event("response.output_text.delta", item_id="msg_1", output_index=0,
                    content_index=0, delta=delta)
    item.update(status="completed", content=[dict(type="output_text",
                                                 text=f"{first} / {second}", annotations=[])])
    yield event("response.output_item.done", output_index=0, item=item)
    response.update(status="completed", output=[item])
    yield event("response.completed", response=response)


def inspect(body, workspace):
    safe = json.dumps(body, ensure_ascii=False)
    if any(secret in safe for secret in ("qa@example.invalid", "B-AB 1234", workspace)):
        raise ValueError
    inputs, tools = body["input"], body["tools"]
    if body != dict(model="gpt-5", stream=True, input=inputs, tools=tools, tool_choice="auto",
                    parallel_tool_calls=True, reasoning={"summary": "auto"}, store=False,
                    include=["reasoning.encrypted_content"]):
        raise ValueError
    if hashlib.sha256(json.dumps(tools, sort_keys=True).encode()).hexdigest() != TOOLS:
        raise ValueError
    if [m["role"] for m in inputs] != ["developer", "developer", "user", "user"]:
        raise ValueError
    for message, count in zip(inputs, [1, 2, 1, 1]):
        if (set(message) != {"type", "role", "id", "content"} or message["type"] != "message"
                or len(message["content"]) != count):
            raise ValueError
        for part in message["content"]:
            if set(part) != {"type", "text"} or part["type"] != "input_text" or not part["text"]:
                raise ValueError
    if "<cwd>[WORKSPACE]</cwd>" not in inputs[2]["content"][0]["text"]:
        raise ValueError
    token = r"(\[EL_[0-9a-f]{32}\])"
    match = re.fullmatch(f"{token} / {token}", inputs[3]["content"][0]["text"])
    if not match or match[1] == match[2]:
        raise ValueError
    return b"".join(events(*match.groups()))


class Destination(BaseHTTPRequestHandler):
    timeout = 3

    def log_message(self, *_):
        pass

    def do_POST(self):
        record = {"valid": False}
        self.server.records.append(record)
        try:
            length = int(self.headers["Content-Length"])
            key = getattr(self.server, "provider_key", None)
            expected = ["Bearer " + key] if key else None
            blocked = ("x-api-key", "session-id", "thread-id", "x-client-request-id", "originator")
            if (self.path != "/v1/responses" or not 0 < length <= 65536
                    or self.headers.get_all("Authorization") != expected
                    or any(k.lower() in blocked or k.lower().startswith("x-codex-")
                           for k in self.headers)):
                raise ValueError
            raw = self.rfile.read(length)
            if len(raw) != length:
                raise ValueError
            body = json.loads(raw.decode())
            reply = inspect(body, self.server.workspace)
            record.update(valid=True, body_bytes=length)
        except (ValueError, KeyError, TypeError, IndexError):
            self.send_error(400)
            return
        self.respond(body, reply, record)

    def respond(self, body, reply, record):
        self.send_response(200)
        self.send_header("Content-Type", "text/event-stream")
        self.send_header("Content-Length", str(len(reply)))
        self.send_header("Connection", "close")
        self.end_headers()
        self.wfile.write(reply)


def run(trust, *, handler=Destination, retries=0):
    with tempfile.TemporaryDirectory() as tmp, ThreadingHTTPServer((HOST, 0), handler) as server:
        home = Path(tmp).resolve()
        server.workspace = home.name
        server.records = []
        flags = ["--codex"]
        if trust:
            context = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
            context.load_cert_chain(trust / "valid.pem", trust / "leaf.key")
            server.socket = context.wrap_socket(server.socket, server_side=True)
            flags.extend(["--ca", trust / "trusted.pem"])
        thread = threading.Thread(target=server.serve_forever, args=(0.05,), daemon=True)
        thread.start()
        try:
            with supervised(home, server.server_port, flags) as (_, port):
                result = invoke(home, port, retries=retries)
        finally:
            server.shutdown()
            thread.join()
    restored = result.stdout.strip() == PROMPT.encode()
    ok = result.returncode == 0 and restored and len(server.records) == 1 and server.records[0]["valid"]
    return dict(ok=ok, restored=restored, empty_output=not result.stdout.strip(),
                exit_code=result.returncode, requests=server.records)


def trial(_, *, trust=None, handler=Destination, retries=0):
    start = time.monotonic()
    client_version = "unknown"
    try:
        client_version = version("codex")
        record = run(trust, handler=handler, retries=retries)
    except (OSError, ValueError, subprocess.SubprocessError) as error:
        record = dict(ok=False, error=type(error).__name__)
    return dict(record, id=uuid.uuid4().hex, client="codex", version=client_version,
                host=platform.platform(), model="gpt-5", login="none", adapter="responses-sse/1",
                upstream="https" if trust else "http", policy="base-email+de-plate/mask",
                input_bytes=len(PROMPT.encode()), expected="one masked request and restored display",
                duration_ms=round((time.monotonic() - start) * 1000, 2))


if __name__ == "__main__":
    main(trial, __doc__)
