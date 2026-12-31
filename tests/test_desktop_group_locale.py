from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]


def test_group_static_text_is_localized_after_the_catalogue_loads() -> None:
    source = (ROOT / "clients/desktop/ui/groups-ui.js").read_text(
        encoding="utf-8"
    )
    initialization = source.split("let request = 0;", 1)[0]
    assert "stringsShown.then" in initialization
    assert "staticText(caption, label)" in source
    assert "staticText(title, 'groups.title')" in source
    assert "strings[roleLabels[member.role]]" in source
    assert "strings[stateLabels[member.state]]" in source


def test_group_ui_test_imports_identity_state() -> None:
    source = (ROOT / "clients/desktop/ui-tests/groups.js").read_text(
        encoding="utf-8"
    )
    assert (
        "await import(new URL('identity-state.js', document.baseURI).href)"
        in source
    )
