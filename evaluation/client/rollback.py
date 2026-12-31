"""Check isolated launch cleanup without reading or editing real user settings."""
import os
from pathlib import Path
import socket
import tempfile

import codex
import opencode
from session import supervised


class LaunchAborted(Exception):
    pass


def check(client, abort):
    with tempfile.TemporaryDirectory() as tmp:
        parent = Path(tmp).resolve()
        settings = parent / "config.toml"
        settings.write_bytes(b"# pre-existing synthetic settings\n")
        previous = settings.stat()
        flags = ["--codex"] if client is codex else []
        with tempfile.TemporaryDirectory(dir=parent) as isolated:
            home = Path(isolated)
            try:
                with supervised(home, 1, flags) as (bridge, port):
                    _, cwd, env = client.command(home, port)
                    assert Path(cwd) == home and Path(env["HOME"]) == home
                    if client is codex:
                        assert Path(env["CODEX_HOME"]) == home
                    if abort:
                        raise LaunchAborted
            except LaunchAborted:
                assert abort
            assert bridge.returncode == 0
            with socket.socket() as sock:
                sock.settimeout(1)
                assert sock.connect_ex((opencode.HOST, port)) != 0
        assert list(parent.iterdir()) == [settings]
        assert settings.read_bytes() == b"# pre-existing synthetic settings\n"
        assert settings.stat().st_mtime_ns == previous.st_mtime_ns


if __name__ == "__main__":
    if not __debug__:
        raise SystemExit("Run without Python optimization")
    before = os.environ.copy()
    for _ in range(30):
        for client in (codex, opencode):
            for abort in (False, True):
                check(client, abort)
    assert os.environ == before
    print("120 clean shutdowns: normal and interrupted setup, isolated settings preserved")
