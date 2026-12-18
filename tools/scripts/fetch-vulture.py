"""Fetch the pinned Vulture wheel for direct use by Docker and CI."""

import hashlib
from pathlib import Path
import sys
from urllib.request import urlopen

URL = (
    "https://files.pythonhosted.org/packages/f5/be/"
    "f935130312330614811dae2ea9df3f395f6d63889eb6c2e68c14507152ee/"
    "vulture-2.16-py3-none-any.whl"
)
SHA256 = "6e0f1c312cef1c87856957e5c2ca9608834a7c794c2180477f30bf0e4cc58eee"
MAX_BYTES = 64 * 1024


def fetch(destination: Path) -> None:
    with urlopen(URL, timeout=60) as response:
        data = response.read(MAX_BYTES + 1)
    if len(data) > MAX_BYTES or hashlib.sha256(data).hexdigest() != SHA256:
        raise ValueError("Vulture wheel failed size or checksum verification")
    destination.write_bytes(data)


if __name__ == "__main__":
    fetch(Path(sys.argv[1]))
