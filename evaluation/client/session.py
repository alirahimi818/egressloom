"""Shared test owner for a single loopback bridge; never modify host settings."""
from contextlib import contextmanager
from http.server import BaseHTTPRequestHandler
from pathlib import Path
import select
import socket
import subprocess

BRIDGE = Path(__file__).resolve().parents[2] / "target/debug/examples/client"


class StreamDestination(BaseHTTPRequestHandler):
    def send_stream(self, reply, *, declared_length=None):
        self.send_response(200)
        self.send_header("Content-Type", "text/event-stream")
        self.send_header("Content-Length", str(len(reply) if declared_length is None else declared_length))
        self.send_header("Connection", "close")
        self.end_headers()
        self.wfile.write(reply)


def control_line(process, timeout):
    if not select.select([process.stdout], [], [], timeout)[0]:
        raise TimeoutError("bridge control")
    return process.stdout.readline(32).strip()


def revoke(process):
    process.stdin.close()
    if control_line(process, 2) != b"cancelled":
        raise ValueError("missing cancellation acknowledgement")


@contextmanager
def supervised(home, destination, flags):
    with subprocess.Popen([BRIDGE, str(destination), *flags, "--supervised"], cwd=home,
                          stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                          stderr=subprocess.PIPE, bufsize=0) as process:
        try:
            port = int(control_line(process, 5))
            if not 0 < port < 65536 or port == destination:
                raise ValueError("unexpected listener")
            yield process, port
            if not process.stdin.closed:
                revoke(process)
            if process.wait(timeout=5) != 0:
                raise ValueError("bridge failed to stop")
            with socket.socket() as sock:
                sock.settimeout(1)
                if sock.connect_ex(("127.0.0.1", port)) == 0:
                    raise ValueError("listener still active")
        finally:
            if not process.stdin.closed:
                process.stdin.close()
            if process.poll() is None:
                try:
                    process.wait(timeout=5)
                except subprocess.TimeoutExpired:
                    process.kill()
                    process.wait()
