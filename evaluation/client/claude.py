"""Independent witness for the bare Claude Code Messages route."""
from http.server import BaseHTTPRequestHandler
import json
import re


def events(first, second):
    def event(kind, **fields):
        data = json.dumps(dict(type=kind, **fields))
        return f"event: {kind}\ndata: {data}\n\n".encode()

    message = dict(id="msg_demo", type="message", role="assistant", content=[],
                   model="claude-test", stop_reason=None, stop_sequence=None,
                   usage=dict(input_tokens=1, output_tokens=0))
    yield event("message_start", message=message)
    yield event("content_block_start", index=0, content_block=dict(type="text", text=""))
    for text in [first[:2], first[2:-1], first[-1:] + " / " + second[:11], second[11:]]:
        yield event("content_block_delta", index=0, delta=dict(type="text_delta", text=text))
    yield event("content_block_stop", index=0)
    yield event("message_delta", delta=dict(stop_reason="end_turn", stop_sequence=None),
                usage=dict(output_tokens=1))
    yield event("message_stop")


def inspect(body):
    text = body["messages"][0]["content"][0]["text"]
    token = r"(\[EL_[0-9a-f]{32}\])"
    match = re.fullmatch(f"{token} / {token}", text)
    if not match or match[1] == match[2] or body != dict(
            model="claude-test", system="Synthetic test.", max_tokens=1024, stream=True,
            messages=[dict(role="user", content=[dict(type="text", text=text)])]):
        raise ValueError
    return b"".join(events(*match.groups()))


class Destination(BaseHTTPRequestHandler):
    def log_message(self, *_):
        pass

    def do_POST(self):
        record = dict(valid=False, route="messages")
        self.server.records.append(record)
        try:
            length = int(self.headers["Content-Length"])
            if (self.path != "/v1/messages?beta=true" or not 0 < length <= 65536
                    or self.headers.get_all("x-api-key") != [self.server.provider_key]
                    or self.headers.get_all("anthropic-version") != ["2023-06-01"]
                    or any(name.lower() not in {"host", "content-type", "content-length",
                                                "accept", "accept-encoding", "user-agent",
                                                "connection", "anthropic-version", "x-api-key"}
                           for name in self.headers)):
                raise ValueError
            raw = self.rfile.read(length)
            if len(raw) != length:
                raise ValueError
            reply = inspect(json.loads(raw))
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
