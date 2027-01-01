"""Run only the synthetic route check, never the general fixture CLI."""
import argparse
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
from zipfile import BadZipFile, ZipFile

import native


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("client", choices=tuple(native.ROUTES))
    parser.add_argument("--settings", type=Path)
    args = parser.parse_args()
    if args.settings is not None:
        os.environ["EGRESSLOOM_SETTINGS"] = str(args.settings.absolute())
    # No sibling lab discovery, checkout, external destination or binary override.
    with tempfile.TemporaryDirectory() as tmp:
        binary = Path(tmp).resolve() / "client"
        with ZipFile(sys.argv[0]) as bundle:
            binary.write_bytes(bundle.read("bin/client"))
        binary.chmod(0o700)
        return native.main([str(binary), args.client, "--self-test"], packaged=True)


try:
    sys.exit(main())
except KeyboardInterrupt:
    sys.exit(130)
except (OSError, ValueError, BadZipFile, KeyError, subprocess.SubprocessError) as error:
    print(json.dumps(dict(ok=False, protected=False, error=type(error).__name__)))
    sys.exit(1)
