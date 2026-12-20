"""Capture the source-bound Desktop frames used in the README."""

from __future__ import annotations

from collections.abc import Callable
from itertools import product
import json
from pathlib import Path
import re
import tempfile
from typing import TYPE_CHECKING

if TYPE_CHECKING:
    import desktop_contracts as dc


def capture(
    case: dc.CaseRunner,
    reports: Path,
    executable: str,
    source: str,
    digest: Callable[[Path], str],
) -> None:
    if re.fullmatch(r"[a-f0-9]{40}", source) is None:
        raise ValueError("README capture requires the exact source SHA")
    output = Path(tempfile.mkdtemp(prefix="readme-shots-", dir=reports))
    captures = {}
    for language in ("en", "ru"):
        flags = ["--ui-test-file"]
        if language == "ru":
            flags.append("--ui-test-ru")
        env = {"DYAPP_SMOKE_RU": "0"}
        with tempfile.TemporaryDirectory(dir=reports) as profile:
            setup_shots = Path(profile) / "setup-shots"
            setup_shots.mkdir()
            peer_id = case(
                f"readme-setup-{language}",
                flags,
                profile,
                extra_env={**env, "DYAPP_UI_SHOTS": str(setup_shots)},
            )
            reopened = case(
                f"readme-capture-{language}",
                [*flags, "--ui-test-step=readme-capture"],
                profile,
                extra_env={**env, "DYAPP_UI_SHOTS": str(output)},
            )
            if reopened != peer_id:
                raise RuntimeError(
                    f"README capture changed the active ID ({language})"
                )
        for screen, width in product(("search", "chat"), (440, 1280)):
            image = output / f"readme-{screen}-{language}-{width}.png"
            if image.stat().st_size == 0:
                raise RuntimeError(f"Empty README capture: {image}")
            captures[image.name] = digest(image)
    (output / "receipt.json").write_text(
        json.dumps(
            {
                "source_sha": source,
                "executable_sha256": digest(Path(executable)),
                "theme": "light",
                "font_percent": 100,
                "captures": captures,
            },
            indent=2,
        )
        + "\n"
    )
