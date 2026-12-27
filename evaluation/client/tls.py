"""Provider-side TLS verification using disposable loopback certificates only."""
import http.client
import json
from pathlib import Path
import select
import ssl
import subprocess
import tempfile
import threading
from http.server import HTTPServer

from certificates import certificates
from faults import AUTH, BODY, PATH, Sink, display
from opencode import HOST, ROOT


class Observer(HTTPServer):
    rejected = 0

    def get_request(self):
        try:
            return super().get_request()
        except ssl.SSLError:
            self.rejected += 1
            raise


def check(home, leaf, root):
    valid = leaf == "valid" and root == "trusted"
    context = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
    context.load_cert_chain(home / (leaf + ".pem"), home / "leaf.key")
    with Observer((HOST, 0), Sink) as server:
        server.mode, server.hits, server.invalid = "normal", 0, False
        server.socket = context.wrap_socket(server.socket, server_side=True)
        worker = threading.Thread(target=server.serve_forever, daemon=True)
        worker.start()
        command = [ROOT / "target/debug/examples/client", str(server.server_port),
                   "--ca", home / (root + ".pem")]
        with subprocess.Popen(command, stdout=subprocess.PIPE, stderr=subprocess.PIPE) as bridge:
            try:
                assert select.select([bridge.stdout], [], [], 5)[0]
                port = int(bridge.stdout.readline())
                for _ in range(30):
                    conn = http.client.HTTPConnection(HOST, port, timeout=5)
                    try:
                        conn.request("POST", PATH, json.dumps(BODY),
                                     {"Authorization": AUTH, "Content-Type": "application/json"})
                        response = conn.getresponse()
                        data = response.read()
                        if valid:
                            assert response.status == 200 and display(data) == "OK qa@example.invalid / B-AB 1234!"
                        else:
                            assert response.status == 502 and not data
                    finally:
                        conn.close()
            finally:
                bridge.terminate()
                bridge.wait(timeout=5)
                server.shutdown()
                worker.join()
        assert not server.invalid
        assert (server.hits, server.rejected) == ((30, 0) if valid else (0, 30))
        print(leaf, root, "HTTP requests:", server.hits, "TLS rejections:", server.rejected)


if __name__ == "__main__":
    if not __debug__:
        raise SystemExit("Run without Python optimization")
    with tempfile.TemporaryDirectory() as directory:
        home = Path(directory)
        certificates(home)
        check(home, "valid", "trusted")
        check(home, "valid", "other")
        check(home, "mismatch", "trusted")
