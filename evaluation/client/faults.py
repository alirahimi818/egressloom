"""HTTP boundary controls; synthetic driver, not actual OpenCode launches."""
import http.client
import json
import re
import select
import subprocess
import threading
from http.server import BaseHTTPRequestHandler, HTTPServer
from opencode import HOST, ROOT, PROMPT, events

PATH = "/v1/chat/completions"
AUTH = "Bearer synthetic"
BODY = dict(model="sample", max_tokens=32000, stream=True,
            stream_options={"include_usage": True},
            messages=[dict(role="system", content="synthetic"), dict(role="user", content=PROMPT)])


class Sink(BaseHTTPRequestHandler):
    def log_message(self, *_):
        pass

    def do_POST(self):
        self.server.hits += 1
        data = self.rfile.read(int(self.headers["Content-Length"]))
        tokens = re.findall(rb"\[EL_[0-9a-f]{32}\]", data)
        if len(tokens) != 2 or b"qa@example.invalid" in data or b"B-AB 1234" in data:
            self.server.invalid = True
            return
        a, b = [v.decode() for v in tokens]
        mode = self.server.mode
        reply = events(a, b)
        if mode == "truncated":
            reply = reply[:-14]
        if mode == "tool":
            reply = reply.replace(b'"content":', b'"tool_calls":')
        if mode == "cancel":
            self.server.started.set()
            self.server.resume.wait(2)
        self.send_response({"redirect": 307, "outage": 503}.get(mode, 200))
        if mode == "redirect":
            self.send_header("Location", PATH)
        self.send_header("Content-Length", str(len(reply)))
        self.send_header("Content-Type", "text/event-stream")
        self.end_headers()
        self.wfile.write(reply)


def display(reply):
    return "".join(json.loads(event[6:])["choices"][0]["delta"].get("content", "")
                   for event in reply.split(b"\n\n") if event.startswith(b"data: {"))


def run(server, port):
    def post(body=BODY, auth=AUTH, cancel=False):
        client = http.client.HTTPConnection(HOST, port, timeout=5)
        try:
            client.request("POST", PATH, json.dumps(body),
                           {"Authorization": auth, "Content-Type": "application/json"})
            if cancel:
                assert server.started.wait(2)
                client.close()
                server.resume.set()
                return
            response = client.getresponse()
            return response.status, response.read()
        finally:
            client.close()

    for _ in range(30):
        before = server.hits
        server.mode = "normal"
        assert post(auth="Bearer wrong") == (403, b"")
        assert post(dict(BODY, tools=[])) == (422, b"")
        assert server.hits == before
        for mode in ("truncated", "tool", "redirect", "outage"):
            server.mode = mode
            assert post() == (502, b"")
        server.mode = "cancel"
        server.started = threading.Event()
        server.resume = threading.Event()
        post(cancel=True)
        server.mode = "title"
        title = dict(BODY, messages=[BODY["messages"][0],
                     dict(role="user", content="Generate a title for this conversation:\n"),
                     BODY["messages"][1]])
        status, reply = post(title)
        assert status == 200 and re.fullmatch(r"OK \[EL_[0-9a-f]{32}\] / \[EL_[0-9a-f]{32}\]!", display(reply))
        status, reply = post()
        assert status == 200 and display(reply) == "OK qa@example.invalid / B-AB 1234!"
        assert server.hits == before + 7 and not server.invalid


def main():
    if not __debug__:
        raise SystemExit("Run without Python optimization")
    with HTTPServer((HOST, 0), Sink) as server:
        server.hits, server.invalid = 0, False
        worker = threading.Thread(target=server.serve_forever, daemon=True)
        worker.start()
        with subprocess.Popen([ROOT / "target/debug/examples/client", str(server.server_port)],
                              stdout=subprocess.PIPE, stderr=subprocess.PIPE) as bridge:
            try:
                assert select.select([bridge.stdout], [], [], 5)[0]
                run(server, int(bridge.stdout.readline()))
            finally:
                bridge.terminate()
                bridge.wait(timeout=5)
                server.shutdown()
                worker.join()
            assert all(re.fullmatch(rb"fixture rejected: (403|422|502)", line)
                       for line in bridge.stderr.read().splitlines())
    print("30/30 cycles: auth, unsupported tools, truncation, tool delta, redirect, outage, disconnect, title, recovery")


if __name__ == "__main__":
    main()
