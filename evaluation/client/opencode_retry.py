"""One real OpenCode retry after a synthetic upstream 503, with fresh mappings."""
import re
import threading

from opencode import Destination, main, trial


def retry_trial(index, *, trust=None):
    seen = set()
    lock = threading.Lock()
    main_attempts = 0

    class RetryDestination(Destination):
        def inspect(self, body, record):
            nonlocal main_attempts
            reply = super().inspect(body, record)
            # Inspect only the two expected prompt tokens. Keep values in memory
            # for this trial; never put tokens or source text in JSON reports.
            tokens = set(re.findall(r"\[EL_[0-9a-f]{32}\]", body["messages"][-1]["content"]))
            with lock:
                record["fresh"] = len(tokens) == 2 and tokens.isdisjoint(seen)
                seen.update(tokens)
                if record["route"] == "main":
                    main_attempts += 1
                    if main_attempts == 1:
                        record["status"] = 503
                        return None
                record["status"] = 200
            return reply

    result = trial(index, handler=RetryDestination, trust=trust)
    records = result.get("requests", [])
    statuses = [r.get("status") for r in records if r.get("route") == "main"]
    titles = [r.get("status") for r in records if r.get("route") == "title"]
    result["expected"] = "one title, main 503 then main 200, six distinct tokens, restored display"
    result["ok"] = (result.get("exit_code") == 0 and result.get("restored") is True
                    and len(records) == 3 and statuses == [503, 200] and titles == [200]
                    and all(r.get("valid") and r.get("fresh") for r in records))
    return result


if __name__ == "__main__":
    main(retry_trial, __doc__)
