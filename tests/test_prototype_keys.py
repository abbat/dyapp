"""Validate desktop production keys against the reference prototype."""

import re
import unittest
from html.parser import HTMLParser
from pathlib import Path

DESKTOP = Path(__file__).resolve().parents[1] / "clients/desktop"


class PrototypeKeys(HTMLParser):
    def __init__(self) -> None:
        super().__init__()
        self.states: set[str] = set()
        self.mappings: list[tuple[str, str]] = []

    def handle_starttag(
        self, tag: str, attrs: list[tuple[str, str | None]]
    ) -> None:
        attributes = dict(attrs)
        self.states.update((attributes.get("data-on") or "").split())
        if (
            tag in {"section", "form", "dialog"}
            or (
                tag == "main"
                and "page" in (attributes.get("class") or "").split()
            )
            or attributes.get("id") in {"chat-detail", "profile-view"}
            or "data-settings-pane" in attributes
            or "data-prototype-key" in attributes
        ):
            pane = attributes.get("data-settings-pane")
            surface = attributes.get("id") or (
                f"settings pane {pane}" if pane else f"<{tag}>"
            )
            key = attributes.get("data-prototype-key") or ""
            self.mappings.append((surface, key))


def unresolved_keys(production: str, prototype: str) -> dict[str, str]:
    live, reference = PrototypeKeys(), PrototypeKeys()
    live.feed(production)
    reference.feed(prototype)
    return {
        surface: key
        for surface, key in live.mappings
        if key not in reference.states
    }


ANDROID_DECLARATION = re.compile(
    r'@PrototypeKey\("([^"]*)"\)\s+(?:@Composable\s+)?'
    r"(?:internal |private )?fun (\w+)\("
)


ANDROID_SURFACE = re.compile(
    r"(?m)^[ \t]*(?:internal |private |public )?fun "
    r"([A-Z]\w*(?:Screen|Form|Dialog|Sheet))\("
)


def inventory_gaps(
    required: set[tuple[str, str]],
    declarations: set[tuple[str, str]],
    functions: set[str],
) -> tuple[set[tuple[str, str]], set[tuple[str, str]]]:
    obsolete = {(name, key) for name, key in required if name not in functions}
    return obsolete, required - declarations - obsolete


class AndroidPrototypeKeys(unittest.TestCase):
    def test_removed_surface_is_reported_as_obsolete(self) -> None:
        removed = ("OldScreen", "old")
        unmapped = ("CurrentScreen", "current")
        self.assertEqual(
            inventory_gaps({removed, unmapped}, set(), {"CurrentScreen"}),
            ({removed}, {unmapped}),
        )

    def test_another_form_cannot_supply_a_missing_screen_key(self) -> None:
        source = """
@Composable
internal fun ProfileDraftScreen() {}
@Composable
@PrototypeKey("profile")
private fun ProfileDraftForm() {}
@Composable
private fun IdentitySheet() {}
"""
        self.assertEqual(
            set(ANDROID_SURFACE.findall(source)),
            {"ProfileDraftScreen", "ProfileDraftForm", "IdentitySheet"},
        )
        self.assertEqual(
            ANDROID_DECLARATION.findall(source),
            [("profile", "ProfileDraftForm")],
        )

    def test_declared_keys_resolve_to_reference_states(self) -> None:
        android = DESKTOP.with_name("android")
        reference = PrototypeKeys()
        reference.feed(
            (android / "prototype/index.html").read_text(encoding="utf-8")
        )
        sources = [
            source.read_text(encoding="utf-8")
            for source in (android / "app/src/main/kotlin").rglob("*.kt")
        ]
        declarations = {
            (name, key)
            for source in sources
            for key, name in ANDROID_DECLARATION.findall(source)
        }
        surfaces = {
            name
            for source in sources
            for name in ANDROID_SURFACE.findall(source)
        }
        # The root host routes to the individual screens.
        self.assertEqual(
            surfaces - {name for name, _ in declarations} - {"MainScreen"},
            set(),
            "Android screens, forms, dialogs and sheets need a prototype key",
        )
        required = {
            ("ChatScreen", "chat"),
            ("WizardNetworkPage", "wizard-network"),
            ("WizardIdentity", "wizard-identity"),
            ("IdentityLoading", "identity-loading"),
            ("StartupStorageError", "startup-storage-error"),
            ("StartupNetworkLoading", "startup-network-loading"),
            ("PickerList", "picker"),
            ("RecoveryDetails", "recovery"),
            ("IdentityDurabilityNotice", "identity-durability-dialog"),
            ("ChatsScreen", "chats"),
            ("SearchScreen", "search"),
            ("ProfileDraftScreen", "profile"),
            ("NetworkDraftScreen", "network"),
            ("SetupScreen", "lock-setup"),
            ("UnlockScreen", "lock-unlock"),
            ("BiometricUnlockScreen", "lock-biometric-unlock"),
            ("DeviceDisconnectDialog", "devices-confirm"),
            ("DeviceDirectoryScreen", "settings-devices"),
            ("NetworkSectionForm", "network"),
            ("ProfileDraftForm", "profile"),
            ("RemoveDialog", "remove-dialog"),
            ("ReadyRemovalDialog", "remove-dialog"),
            ("RemovalWaiting", "remove-loading"),
            ("RemovalReadFailure", "remove-read-failed"),
            ("ChatClearDialog", "chat-clear-dialog"),
            ("ChatForwardDialog", "chat-forward-dialog"),
            ("RenameDialog", "chat-rename-dialog"),
            ("FirstRunReceiveScreen", "link-receive-wizard-intro"),
            ("LinkReceiveScreen", "link-receive-intro"),
            ("LanguageDialog", "settings-language-dialog"),
            ("LockSettingsScreen", "lock-settings"),
            ("ProfileViewScreen", "profile-view"),
            ("PublishDialog", "publish-dialog"),
            ("RemovePhotoDialog", "photo-remove-dialog"),
            ("IdentitySettingsScreen", "settings"),
            ("BlockedCard", "settings-blocked"),
            ("PassedCard", "settings-passed"),
            ("IdentityCollection", "settings-identities-screen"),
            ("ReceivedProfileViews", "settings-views"),
            ("AboutWithDiagnostics", "settings-about"),
            ("PhotoSettings", "settings-photos"),
            ("PrivacySettings", "settings-privacy"),
            ("AccountSettings", "settings-account"),
            ("AppearanceCard", "settings-appearance"),
            ("NoticeCard", "settings-notifications"),
            ("UpdateNoticeDialog", "update-notice-package"),
            ("LinkReviewForm", "link-review-ready"),
            ("LinkApprovalDialog", "owner-code"),
            ("MediaCacheDialog", "media-cache-confirm"),
            ("ChatPhotoDraftDialog", "chat-photo-draft"),
            ("ProfileShareDialog", "profile-share-dialog"),
            ("StickerPickerDialog", "sticker-picker-ready"),
            ("StickerDeleteDialog", "delete-dialog"),
            ("ChatDeleteConfirm", "delete-dialog"),
            ("ClearOrBlockConfirm", "chat-block-dialog"),
            ("SavedStickerDialog", "stickers-ready"),
            ("SavedStickerManagerView", "stickers-ready"),
            ("ClearDialogView", "chat-clear-dialog"),
            ("ShellIdentitySheet", "switcher"),
            ("SavedStickerRemoveDialog", "stickers-remove-dialog"),
        }
        functions = {
            name
            for source in sources
            for name in re.findall(
                r"(?m)^[ \t]*(?:(?:internal|private|public) )?fun (\w+)\(",
                source,
            )
        }
        obsolete, missing = inventory_gaps(required, declarations, functions)
        self.assertFalse(
            obsolete or missing,
            f"Obsolete Android mappings: {sorted(obsolete)}. "
            f"Missing keys: {sorted(missing)}.",
        )
        self.assertEqual(
            {key for _, key in declarations} - reference.states, set()
        )


DESKTOP_SURFACES = {
    "boot",
    "chat-clear-dialog",
    "chat-composer",
    "chat-detail",
    "chat-delete-dialog",
    "chat-edit-dialog",
    "chat-edit-form",
    "chat-forward-dialog",
    "chat-forward-form",
    "chat-forget-packs-dialog",
    "chat-rename-dialog",
    "chat-rename-form",
    "chats-area",
    "device-code-dialog",
    "device-confirm-dialog",
    "disconnect",
    "link",
    "link-review-dialog",
    "network",
    "network-area",
    "node",
    "notifications",
    "photo-keep-dialog",
    "photo-mode",
    "photo-remove-dialog",
    "picker",
    "privacy",
    "profile",
    "profile-area",
    "profile-search-recovery",
    "publish-dialog",
    "recovery",
    "remove",
    "revoked",
    "search",
    "search-area",
    "settings",
    "settings-views",
    "settings pane about",
    "settings pane account",
    "settings pane appearance",
    "settings pane blocked",
    "settings pane devices",
    "settings pane identities",
    "settings pane node",
    "settings pane notifications",
    "settings pane passed",
    "settings pane photos",
    "settings pane privacy",
    "profile-view",
    "setup",
    "sticker-manager",
    "sticker-picker",
    "sticker-remove-dialog",
    "unlike-dialog",
    "verify-dialog",
    "wizard-network",
}


def obsolete_desktop_surfaces(production: str, expected: set[str]) -> set[str]:
    live = PrototypeKeys()
    live.feed(production)
    return expected - {surface for surface, _ in live.mappings}


class DesktopPrototypeKeys(unittest.TestCase):
    def test_interest_editor_ids_have_prototype_parity(self) -> None:
        required = {
            "profile-about",
            "profile-interest-items",
            "profile-interests",
            "profile-interest-add",
            "profile-interests-hint",
        }
        prototype = (DESKTOP / "prototype/index.html").read_text(
            encoding="utf-8"
        )
        identifiers = set(re.findall(r'id="([^"]+)"', prototype))
        self.assertTrue(required <= identifiers)
        for identifier in sorted(required):
            with self.subTest(identifier=identifier):
                missing = prototype.replace(f'id="{identifier}"', "", 1)
                remaining = set(re.findall(r'id="([^"]+)"', missing))
                self.assertIn(identifier, required - remaining)

    def test_removed_production_surface_is_obsolete(self) -> None:
        self.assertEqual(
            obsolete_desktop_surfaces(
                '<form id="current"></form>', {"current", "old"}
            ),
            {"old"},
        )

    def test_production_keys_resolve_to_reference_states(self) -> None:
        production = (DESKTOP / "ui/index.html").read_text(encoding="utf-8")
        prototype = (DESKTOP / "prototype/index.html").read_text(
            encoding="utf-8"
        )
        self.assertEqual(
            obsolete_desktop_surfaces(production, DESKTOP_SURFACES),
            set(),
            "Remove obsolete desktop entries from the prototype inventory",
        )
        self.assertEqual(unresolved_keys(production, prototype), {})

    def test_generated_profile_pickers_have_a_reference_state(self) -> None:
        source = (DESKTOP / "ui/profile-choice.js").read_text(encoding="utf-8")
        reference = PrototypeKeys()
        reference.feed(
            (DESKTOP / "prototype/index.html").read_text(encoding="utf-8")
        )
        keys = re.findall(
            r"dialog\.dataset\.prototypeKey = '([^']+)';", source
        )
        self.assertEqual(keys, ["profile-goal-dialog"])
        self.assertIn(keys[0], reference.states)

    def test_unmapped_settings_pane_fails(self) -> None:
        self.assertEqual(
            unresolved_keys('<div data-settings-pane="new"></div>', ""),
            {"settings pane new": ""},
        )

    def test_unmapped_form_fails(self) -> None:
        self.assertEqual(
            unresolved_keys('<form id="new"></form>', ""),
            {"new": ""},
        )

    def test_mapped_form_cannot_hide_an_unmapped_form(self) -> None:
        self.assertEqual(
            unresolved_keys(
                '<form></form><form data-prototype-key="edit"></form>',
                '<div data-on="edit"></div>',
            ),
            {"<form>": ""},
        )

    def test_removed_reference_state_invalidates_key(self) -> None:
        self.assertEqual(
            unresolved_keys(
                '<dialog id="edit" data-prototype-key="edit-dialog"></dialog>',
                '<div data-on="other-dialog"></div>',
            ),
            {"edit": "edit-dialog"},
        )
