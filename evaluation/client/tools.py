"""Loopback-only OpenCode acceptance probe for a single fixed grep operation."""
import hashlib
import json
import re
from functools import partial
from opencode import Destination, events, main, trial

# Canonicalized from OpenCode 1.19.6 via the direct synthetic destination.
SCHEMA_DIGEST = "2ff7f3941006556ad9d27690bfac8d77dbf20ad3ae5ef50c0c3e24d5e15c8f2c"
ARGUMENTS = '{"pattern":"vehicle","include":"fixture.txt"}'
CALL = dict(id="call_one", type="function", function=dict(name="grep", arguments=ARGUMENTS))


def tool_events():
    def event(delta, finish=None):
        value = dict(id="chatcmpl-demo", model="sample", created=1,
                     object="chat.completion.chunk",
                     choices=[dict(index=0, delta=delta, finish_reason=finish)])
        return ("data: " + json.dumps(value) + "\n\n").encode()
    return (event(dict(role="assistant", tool_calls=[dict(CALL, index=0)]))
            + event({}, "tool_calls") + b"data: [DONE]\n\n")


class GrepDestination(Destination):
    def inspect(self, body, record):
        safe = json.dumps(body, ensure_ascii=False)
        if "qa@example.invalid" in safe or "B-AB 1234" in safe or self.server.home.name in safe:
            raise ValueError
        messages = body["messages"]
        roles = [message["role"] for message in messages]
        title = roles == ["system", "user", "user"]
        tool = roles == ["system", "user", "assistant", "tool"]
        if not (title or tool or roles == ["system", "user"]):
            raise ValueError
        record["route"] = "title" if title else "tool" if tool else "main"
        expected = dict(model="sample", max_tokens=32000, stream=True,
                        stream_options={"include_usage": True}, messages=messages)
        if not title:
            tools = body["tools"]
            if hashlib.sha256(json.dumps(tools, sort_keys=True).encode()).hexdigest() != SCHEMA_DIGEST:
                raise ValueError
            expected.update(tools=tools, tool_choice="auto")
        if body != expected:
            raise ValueError
        token = r"(\[EL_[0-9a-f]{32}\])"
        email = re.fullmatch(f'"Check {token}"', messages[2 if title else 1]["content"])
        if not email:
            raise ValueError
        if title:
            if messages[1]["content"] != "Generate a title for this conversation:\n":
                raise ValueError
            return events("Title", email[1])
        if not tool:
            return tool_events()
        if (messages[2] != dict(role="assistant", content="", tool_calls=[CALL])
                or messages[3].get("tool_call_id") != CALL["id"]):
            raise ValueError
        fixture = "[WORKSPACE]/work/fixture.txt"
        prefix = f"Found 1 matches\n{fixture}:\n  Line 1: vehicle="
        plate = re.fullmatch(re.escape(prefix) + token, messages[3]["content"])
        if not plate or plate[1] == email[1]:
            raise ValueError
        return events(email[1], plate[1])


if __name__ == "__main__":
    main(partial(trial, handler=GrepDestination, prompt="Check qa@example.invalid", grep=True), __doc__)
