"""Send an Android release failure report to the host on Docker stdout."""

import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile


def main() -> int:
    with tempfile.TemporaryDirectory(prefix="android-hardening-") as work:
        diagnostic = Path(work) / "hardening.log"
        status = subprocess.run(
            sys.argv[1:],
            env=dict(os.environ, DYAPP_ANDROID_HARDENING_LOG=str(diagnostic)),
            stdout=sys.stderr,
            check=False,
        ).returncode
        if status and diagnostic.is_file():
            with diagnostic.open("rb") as stream:
                shutil.copyfileobj(stream, sys.stdout.buffer)
        return status if status >= 0 else 128 - status


if __name__ == "__main__":
    raise SystemExit(main())
