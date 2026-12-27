"""Exercise the Responses HTTP boundary using a fresh synthetic Codex request."""
from http.server import BaseHTTPRequestHandler, HTTPServer
import http.client
import json
from pathlib import Path
import select
import subprocess
import tempfile
import threading

from codex import ROOT, HOST, invoke

PATH = "/v1/responses"


class Sink(BaseHTTPRequestHandler):
    def log_message(self, *_):
        pass

    def do_POST(self):
        raw = self.rfile.read(int(self.headers["Content-Length"]))
        if self.server.capture:
            # One direct mock request establishes the shape; never persist it.
            self.server.documents.append(json.loads(raw))
            self.send_error(400)
            return
        self.server.requests += 1
        self.server.leak |= any(term in raw for term in (b"qa@example.invalid", b"B-AB 1234"))
        # A tool event must not be interpreted as display output.
        reply = (b'event: response.function_call_arguments.delta\n'
                 b'data: {"type":"response.function_call_arguments.delta","delta":"bad"}\n\n')
        self.send_response(200)
        self.send_header("Content-Type", "text/event-stream")
        self.send_header("Content-Length", str(len(reply)))
        self.end_headers()
        self.wfile.write(reply)


def post(port, body, expected, path=PATH, auth=False):
    conn = http.client.HTTPConnection(HOST, port, timeout=5)
    headers = {"Content-Type": "application/json"}
    if auth:
        headers["Authorization"] = "Bearer synthetic"
    try:
        conn.request("POST", path, json.dumps(body, ensure_ascii=False, separators=(",", ":")).encode(), headers)
        response = conn.getresponse()
        assert response.status == expected and not response.read(), (response.status, expected)
    finally:
        conn.close()


def exercise(server, home):
    server.documents, server.capture = [], True
    server.leak, server.requests = False, 0
    invoke(home, server.server_port)
    assert len(server.documents) == 1
    original = server.documents.pop()
    server.capture = False
    command = [ROOT / "target/debug/examples/client", str(server.server_port), "--codex"]
    with subprocess.Popen(command, cwd=home, stdout=subprocess.PIPE, stderr=subprocess.PIPE) as bridge:
        try:
            assert select.select([bridge.stdout], [], [], 5)[0]
            port = int(bridge.stdout.readline())
            attachment = {"type": "input_image", "image_url": "https://fixture.invalid/image"}
            last = original["input"][-1]
            altered = original["input"][:-1] + [dict(last, content=last["content"] + [attachment])]
            for _ in range(30):
                before = server.requests
                post(port, original, 403, auth=True)
                post(port, original, 404, path="/v1/chat/completions")
                post(port, dict(original, input=altered), 422)
                post(port, dict(original, tools=[]), 422)
                post(port, dict(original, unsupported=True), 422)
                assert server.requests == before
                post(port, original, 502)
                assert server.requests == before + 1 and not server.leak
        finally:
            bridge.terminate()
            bridge.wait(timeout=5)


if __name__ == "__main__":
    if not __debug__:
        raise SystemExit("Run without Python optimization")
    with tempfile.TemporaryDirectory() as tmp, HTTPServer((HOST, 0), Sink) as server:
        worker = threading.Thread(target=server.serve_forever, daemon=True)
        worker.start()
        try:
            exercise(server, Path(tmp).resolve())
        finally:
            server.shutdown()
            worker.join()
    print("30/30 cycles: 150 rejected before dispatch, 30 unsupported tool streams withheld")
