"""Verify isolated delivery, refusal, transport failures, cancellation and recovery."""
from pathlib import Path
import tempfile

CONFIG = {"claude": ".claude/settings.json", "codex": ".codex/config.toml",
          "opencode": ".config/opencode/opencode.json"}


def inventory(home):
    # Never follow links or read unexpected client files.
    return {path: path.lstat() for path in home.rglob("*")}


def verify(run, root, client):
    with tempfile.TemporaryDirectory(dir=root) as parent:
        home = Path(parent)
        config = home / CONFIG[client]
        config.parent.mkdir(parents=True)
        content = b"# synthetic parent\n" if client == "codex" else b"{}\n"
        config.write_bytes(content)
        original = inventory(home)
        for phase in ("initial", "disabled", "untrusted", "redirect", "outage",
                      "ambiguous", "tool", "protocol", "disconnect", "truncated", "cancel", "recovery"):
            with tempfile.TemporaryDirectory(dir=root) as scratch:
                passed = run(Path(scratch), phase, home)
            current = inventory(home)
            if (original.keys() != current.keys()
                    or any((old.st_ino, old.st_mtime_ns, old.st_mode) !=
                           (current[p].st_ino, current[p].st_mtime_ns, current[p].st_mode)
                           for p, old in original.items())
                    or config.read_bytes() != content):
                return "parent-settings"
            if not passed:
                return phase
    return None
