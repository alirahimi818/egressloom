"""Resolve a lab client without touching the user's client configuration."""
from functools import lru_cache
import os
from pathlib import Path
import re
import shutil
import subprocess
import tempfile

LAB = Path(__file__).resolve().parents[2].parent / ".egressloom-local/.lab/node_modules/.bin"


def executable(name, *, prefer_lab=True):
    candidate = LAB / name
    if prefer_lab and candidate.is_file() and os.access(candidate, os.X_OK):
        return candidate
    located = shutil.which(name)
    if not located:
        raise FileNotFoundError(name)
    return Path(located).absolute()


@lru_cache
def version(name):
    with tempfile.TemporaryDirectory() as home:
        env = dict(PATH=os.environ["PATH"], HOME=home, CODEX_HOME=home,
                   OPENCODE_DISABLE_AUTOUPDATE="true", OPENCODE_DISABLE_MODELS_FETCH="true")
        result = subprocess.run([executable(name), "--version"], env=env, cwd=home,
                                capture_output=True, timeout=10, check=True)
    match = re.fullmatch(rb"(?:codex-cli )?([0-9]+\.[0-9]+\.[0-9]+)", result.stdout.strip())
    if not match:
        raise ValueError("unrecognized client version")
    return match[1].decode("ascii")
