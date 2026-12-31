"""Inject one provider 503 and compare real Codex with zero vs one request retry."""
import re

from codex import Destination, main, trial


class RetryDestination(Destination):
    def respond(self, body, reply, record):
        # The base witness already validated both tokens and the complete request.
        # Keep the first attempt's tokens in memory only, never in the JSON report.
        text = body["input"][-1]["content"][0]["text"]
        tokens = set(re.findall(r"\[EL_[0-9a-f]{32}\]", text))
        if len(self.server.records) == 1:
            self.server.initial = tokens
            record["provider_status"] = 503
            self.send_response(503)
            self.send_header("Content-Length", "0")
            self.send_header("Connection", "close")
            self.end_headers()
            return
        record.update(provider_status=200, fresh_tokens=tokens.isdisjoint(self.server.initial))
        super().respond(body, reply, record)


def attempt(retries, trust):
    record = trial(None, trust=trust, handler=RetryDestination, retries=retries)
    requests = record.get("requests", [])
    expected = [503, 200] if retries else [503]
    valid = (all(request["valid"] for request in requests)
             and [request.get("provider_status") for request in requests] == expected)
    if retries:
        ok = valid and requests[1]["fresh_tokens"] and record["exit_code"] == 0 and record["restored"]
    else:
        ok = valid and record["exit_code"] > 0 and record["empty_output"]
    record.update(ok=ok, request_max_retries=retries,
                  expected="fresh masked retry and restored display" if retries
                  else "single masked attempt, failed CLI and no output")
    return record


def compare(_, *, trust=None):
    cases = [attempt(retries, trust) for retries in (0, 1)]
    return dict(ok=all(case["ok"] for case in cases), cases=cases)


if __name__ == "__main__":
    main(compare, __doc__)
