"""Synthetic ordering and replay controls for the single-use grep bridge."""
import http.client
from http.server import HTTPServer
import json
from pathlib import Path
import select
import subprocess
import tempfile
import threading

from faults import AUTH, BODY, PATH, display
from opencode import HOST, ROOT
from tools import CALL, GrepDestination


def post(port, document):
    client = http.client.HTTPConnection(HOST, port, timeout=5)
    try:
        client.request("POST", PATH, json.dumps(document),
                       {"Authorization": AUTH, "Content-Type": "application/json"})
        response = client.getresponse()
        return response.status, response.read()
    finally:
        client.close()


def cycle(server):
    schema = json.loads((ROOT / "src/adapters/chat/grep.json").read_text())
    messages = [dict(role="system", content="synthetic"),
                dict(role="user", content='"Check qa@example.invalid"')]
    start = dict(BODY, messages=messages, tools=schema, tool_choice="auto")
    result = dict(start, messages=messages + [
        dict(role="assistant", content="", tool_calls=[CALL]),
        dict(role="tool", tool_call_id="call_one",
             content=f"Found 1 matches\n{server.home}/work/fixture.txt:\n  Line 1: vehicle=B-AB 1234")
    ])
    server.records = []
    with subprocess.Popen([ROOT / "target/debug/examples/client", str(server.server_port), "--grep"],
                          cwd=server.home, stdout=subprocess.PIPE, stderr=subprocess.PIPE) as bridge:
        try:
            assert select.select([bridge.stdout], [], [], 5)[0]
            port = int(bridge.stdout.readline())
            assert post(port, result) == (409, b"")
            status, data = post(port, start)
            assert status == 200 and b"tool_calls" in data
            assert post(port, start) == (409, b"")
            status, data = post(port, result)
            assert status == 200 and display(data) == "OK qa@example.invalid / B-AB 1234!"
            assert post(port, result) == (409, b"")
            assert post(port, start) == (409, b"")
        finally:
            bridge.terminate()
            bridge.wait(timeout=5)
    assert [r["route"] for r in server.records] == ["main", "tool"]
    assert all(r["valid"] for r in server.records)


if __name__ == "__main__":
    if not __debug__:
        raise SystemExit("Run without Python optimization")
    with tempfile.TemporaryDirectory() as home, HTTPServer((HOST, 0), GrepDestination) as server:
        server.home = Path(home).resolve()
        worker = threading.Thread(target=server.serve_forever, daemon=True)
        worker.start()
        try:
            for _ in range(30):
                cycle(server)
        finally:
            server.shutdown()
            worker.join()
    print("30/30 ordered cycles, 120 out-of-order or repeated requests blocked before dispatch")
