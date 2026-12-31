from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]


def test_native_read_paths_use_shared_selection() -> None:
    offenders = []
    for relative in ("clients/desktop", "rust/ffi/src"):
        for path in (ROOT / relative).rglob("*.rs"):
            if "tests" in path.parts or path.name in {"ios_ui_fixtures.rs"}:
                continue
            source = path.read_text(encoding="utf-8")
            for pattern in (
                ".get_profile(",
                ".get_media(",
                "Scores::default()",
            ):
                if pattern in source:
                    offenders.append(f"{path.relative_to(ROOT)}: {pattern}")
    assert offenders == []


def test_core_fallback_readbacks_share_selection() -> None:
    adoption = (ROOT / "rust/client/src/publish/adoption_photos.rs").read_text(
        encoding="utf-8"
    )
    mailbox = (ROOT / "rust/client/src/session/mailbox_failure.rs").read_text(
        encoding="utf-8"
    )
    assert ".get_media(" not in adoption
    assert "fetch_thumbnail_with_scores" in adoption
    assert "crate::profiles::newest" in mailbox
    assert "crate::scores::first" in mailbox
