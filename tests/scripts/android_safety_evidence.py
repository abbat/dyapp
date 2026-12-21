"""Keep completed contact safety PNG images from the primary emulator."""

from pathlib import Path
import subprocess
import sys

PNG_HEADER = b"\x89PNG\r\n\x1a\n\x00\x00\x00\rIHDR"
PNG_END = b"\x00\x00\x00\x00IEND\xaeB\x60\x82"
FRAMES = tuple(
    f"contact-safety-{state}-{language}.png"
    for language in ("en", "ru")
    for state in ("foreign", "matched", "invalid")
)


def read_frame(name: str) -> bytes:
    # A raw shell preserves binary stdout and reports the remote cat status.
    output = subprocess.run(
        [
            "adb",
            "-s",
            "emulator-5554",
            "shell",
            "-T",
            "run-as",
            "com.dyapp",
            "cat",
            f"files/{name}",
        ],
        capture_output=True,
        check=True,
        timeout=30,
    )
    if not output.stdout.startswith(PNG_HEADER) or not output.stdout.endswith(
        PNG_END
    ):
        raise ValueError("incomplete PNG or unexpected transfer bytes")
    return output.stdout


def collect(report: Path) -> int:
    missing = 0
    for name in FRAMES:
        try:
            data = read_frame(name)
            (report / name).write_bytes(data)
        except (OSError, ValueError, subprocess.SubprocessError) as error:
            missing += 1
            print(f"Android safety capture {name}: {error}", file=sys.stderr)
    return int(missing != 0)


if __name__ == "__main__":
    capture_status = collect(Path(sys.argv[1]))
    sys.exit(int(sys.argv[2]) or capture_status)
