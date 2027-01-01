"""Package an unsigned native diagnostic and its independent local witness."""
from pathlib import Path
import sys
import tempfile
from zipfile import ZipFile, ZIP_DEFLATED

root = Path(__file__).resolve().parents[3]
out = Path(sys.argv[1])
archive = out / ("egressloom-check-" + sys.argv[2] + ".pyz")
with tempfile.TemporaryDirectory(dir=out) as stage:
    candidate = Path(stage) / archive.name
    with ZipFile(candidate, "w", compression=ZIP_DEFLATED) as bundle:
        bundle.write(root / "LICENSE", "LICENSE")
        bundle.write(Path(__file__).with_name("entry.py"), "__main__.py")
        bundle.write(out / "release/examples/client", "bin/client")
        for module in ("native", "certificates", "claude", "codex", "opencode",
                       "discovery", "portable", "session", "self_test"):
            bundle.write(root / "evaluation/client" / (module + ".py"), module + ".py")
    candidate.replace(archive)
print(archive)
