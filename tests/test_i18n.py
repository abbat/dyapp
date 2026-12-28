"""D1: visible UI strings come from the platform catalogues."""

import csv
import importlib.util
import json
from pathlib import Path
import re
import unittest

ROOT = Path(__file__).resolve().parents[1]
SPEC = importlib.util.spec_from_file_location(
    "repository_i18n", ROOT / "tests/scripts/check-repository.py"
)
assert SPEC is not None and SPEC.loader is not None, (
    "Python source loader is unavailable"
)
CHECK = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(CHECK)
APPLE = json.dumps({"strings": {"status.ready": {}}})


class I18n(unittest.TestCase):
    def test_literals_and_unknown_keys_fail(self) -> None:
        texts = {
            CHECK.CATALOGUES["apple"]: APPLE,
            CHECK.CATALOGUES["desktop"]: '{"app.name": "DYApp"}',
            "clients/android/app/src/main/kotlin/A.kt": (
                'Text("Ready")\nText(stringResource(R.string.x))\n'
            ),
            "clients/android/app/src/test/kotlin/T.kt": 'Text("test only")\n',
            "clients/ios/DYApp/ContentView.swift": (
                'Text("status.ready")\nText("Ready")\nText(peerId)\n'
            ),
            "clients/desktop/ui/index.html": (
                '<title data-i18n="app.name"></'
                "title><style>p{}</style><p "
                'data-i18n="gone"></p><b>Hi</'
                "b><script>x()</"
                "script>"
            ),
        }
        self.assertEqual(
            CHECK.i18n_errors(texts),
            [
                (
                    "clients/android/app/src/main/kotlin/A.kt: Text with a "
                    "literal; use "
                    "stringResource"
                ),
                (
                    "clients/desktop/ui/index.html: literal text 'Hi'; use "
                    "data-i18n"
                ),
                (
                    "clients/desktop/ui/index.html: data-i18n key 'gone' not "
                    "in clients/desktop/ui/i18n/en."
                    "json"
                ),
                (
                    "clients/ios/DYApp/ContentView.swift: Text key 'Ready' "
                    "not in clients/ios/DYApp/Localizable."
                    "xcstrings"
                ),
            ],
        )

    def test_russian_catalogues_cover_current_keys(self) -> None:
        names = set(CHECK.CATALOGUES.values()) | set(CHECK.RUSSIAN.values())
        texts = {name: (ROOT / name).read_text() for name in names}
        self.assertEqual(CHECK.translation_errors(texts), [])
        russian = CHECK.RUSSIAN["desktop"]
        texts[russian] = texts[russian].replace(
            '"status.ready": "Готово",', ""
        )
        errors = CHECK.translation_errors(texts)
        self.assertIn("status.ready", " ".join(errors))

    def test_russian_disabling_terms_cover_copy_and_manuals(self) -> None:
        message = "Выключить сохранение оригиналов"
        source = json.dumps(
            {"android.cache.disable.request": message}, ensure_ascii=False
        )
        errors = CHECK.russian_disabling_errors(
            {
                "i18n/ru.json": source,
                "clients/desktop/prototype/strings.js": "Превью отключено",
                "docs/manuals/ios.ru.md": "Выключите хранение оригиналов",
                "docs/manuals/ios.md": source,
            }
        )
        self.assertEqual(
            errors,
            [
                "docs/manuals/ios.ru.md:1: use отключ- for disabling",
                "i18n/ru.json:1: use отключ- for disabling",
            ],
        )

    def test_russian_seeking_choices_are_contextual(self) -> None:
        canonical = json.loads((ROOT / "i18n/ru.json").read_text())
        messages = json.loads((ROOT / "i18n/catalogue.json").read_text())[
            "messages"
        ]
        genders = {
            "Woman": ("Женщина", "Женщину"),
            "Man": ("Мужчина", "Мужчину"),
            "NonBinary": ("Небинарный", "Небинарного человека"),
            "Other": ("Другое", "Человека другого гендера"),
        }
        for choice, (standalone, seeking) in genders.items():
            with self.subTest(choice=choice):
                self.assertEqual(
                    canonical[f"shared.profile.value.gender.{choice}"],
                    standalone,
                )
                key = f"shared.profile.value.seeking.gender.{choice}"
                self.assertEqual(canonical[key], seeking)
                self.assertEqual(
                    list(messages[key]["bindings"]["android"]),
                    [f"profile_seeking_gender_{choice}"],
                )

    def test_ui_uses_id_for_the_key_backed_entity(self) -> None:
        obsolete = re.compile(
            r"\b(?:identit(?:y|ies)|(?:идентичност|личност)\w*|"
            r"её (?:ключ|профиль|локальные файлы))\b",
            re.IGNORECASE,
        )
        for lang in ("en", "ru"):
            with self.subTest(language=lang):
                catalogue = json.loads(
                    (ROOT / f"i18n/{lang}.json").read_text()
                )
                self.assertEqual(
                    [
                        key
                        for key, value in catalogue.items()
                        if any(
                            obsolete.search(text)
                            for text in (
                                value.values()
                                if isinstance(value, dict)
                                else (value,)
                            )
                        )
                    ],
                    [],
                    "Use ID for the key-backed entity",
                )

        value_literal = re.compile(
            r"^\s*(?:'[^']+':\s*)?'((?:[^'\\]|\\.)*)',?\s*$"
        )
        for client in ("android", "desktop"):
            with self.subTest(prototype=client):
                path = ROOT / f"clients/{client}/prototype/strings.js"
                lines = path.read_text(encoding="utf-8").splitlines()
                hits = [
                    number
                    for number, line in enumerate(lines, 1)
                    if (value := value_literal.fullmatch(line))
                    and obsolete.search(value[1])
                ]
                self.assertEqual(hits, [], "Use ID in prototype text")

    def test_russian_copy_preserves_peer_id(self) -> None:
        english = json.loads((ROOT / "i18n/en.json").read_text())
        russian = json.loads((ROOT / "i18n/ru.json").read_text())
        for key, value in english.items():
            if isinstance(value, str) and "Peer ID" in value:
                with self.subTest(key=key):
                    self.assertIn("Peer ID", russian[key])

    def test_desktop_clear_failure_describes_an_unconfirmed_result(
        self,
    ) -> None:
        expected = {
            "en": (
                "Could not confirm that the chat was cleared. "
                "Reopen the chat and check its history before trying again."
            ),
            "ru": (
                "Не удалось подтвердить очистку переписки. "
                "Откройте её заново и проверьте историю "
                "перед повторной попыткой."
            ),
        }
        for language, message in expected.items():
            with self.subTest(language=language):
                catalogue = (
                    ROOT / "clients/desktop/ui/i18n" / f"{language}.json"
                )
                strings = json.loads(catalogue.read_text(encoding="utf-8"))
                self.assertEqual(strings["chats.clearFailed"], message)

    def test_mobile_block_help_explains_pending_revocation(self) -> None:
        expected = {
            "en": ("right away", "network token revocation is still pending"),
            "ru": ("сразу", "отзыв сетевых токенов ещё не подтверждён"),
        }
        for language, (immediate, pending) in expected.items():
            with self.subTest(language=language):
                copy = json.loads(
                    (ROOT / "i18n" / f"{language}.json").read_text(
                        encoding="utf-8"
                    )
                )
                hint = copy["shared.settings.blockedHint"]
                self.assertIn(immediate, hint)
                self.assertIn(pending, hint)
                self.assertIn(copy["shared.settings.blocked.retry"], hint)

    def test_interface_copy_inventory_matches_canonical_bindings(self) -> None:
        directory = ROOT / "i18n"
        messages = json.loads(
            (directory / "catalogue.json").read_text(encoding="utf-8")
        )["messages"]
        with (directory / "interface-copy-inventory.csv").open(
            encoding="utf-8", newline=""
        ) as inventory:
            reader = csv.DictReader(inventory)
            self.assertEqual(
                reader.fieldnames,
                ["key", "client", "screen", "recovery_action", "disposition"],
            )
            rows = list(reader)
        keys = [row["key"] for row in rows]
        self.assertTrue(keys, "No interface copy has been inventoried")
        self.assertEqual(keys, sorted(set(keys)))

        english = json.loads(
            (directory / "en.json").read_text(encoding="utf-8")
        )
        identifier = re.compile(
            r"fail|error|empty|unavailable|invalid|missing|"
            r"unreadable|unsupported|expired|offline|unreachable|"
            r"noResults|noMatch|noPublicFields|noSavedDraft|"
            r"too(?:Large|Small|Long)",
            re.IGNORECASE,
        )
        wording = re.compile(
            r"(^|[.!?] )(Cannot|Can.t|No |Nothing |Not enough|Unable|Failed|"
            r"Unavailable)|could not|couldn.t|not available|"
            r"try again|try later|there (?:are|is) no |"
            r"\b(?:count|messages:|traffic:) unavailable\b",
            re.IGNORECASE,
        )
        # These matches are instructions, progress, success, or option labels.
        reviewed = {
            "android.favorites.hint",
            "android.owner.preparing",
            "desktop.chats.blocked.notNeeded",
            "desktop.favorites.hint",
            "desktop.search.blocked.notNeeded",
            "desktop.settings.blocked.notNeeded",
            "shared.chats.blockedNotNeeded",
            "shared.linkReview.intro",
            "shared.profile.value.relationship.goal.Casual",
        }
        # Runtime states whose keys and wording do not match the patterns.
        candidates = {
            "android.chat.photo.gone",
            "android.devices.read.saved",
            "android.devices.read.verified.saved",
            "android.favorites.blocked",
            "android.link.receive.admission",
            "android.link.receive.cancelled",
            "android.link.receive.destination",
            "android.link.receive.pending",
            "android.link.receive.unconfirmed",
            "android.link.review.photo.not.loaded",
            "android.link.setup.authorization",
            "android.link.setup.private.review",
            "android.link.setup.review",
            "android.link.setup.revoked",
            "android.link.setup.selection",
            "android.link.setup.unlisted",
            "android.lock.device.credential",
            "android.lock.no.screen.lock",
            "android.network.cancelled",
            "android.network.wrong",
            "android.network.wrong.settings",
            "android.notice.blocked",
            "android.privacy.preference.unknown",
            "android.profile.age.unknown",
            "android.recovery.deleting",
            "android.recovery.incomplete",
            "android.search.recovery.link.pending",
            "android.search.recovery.pending",
            "android.search.recovery.review",
            "android.search.recovery.review.required",
            "android.search.recovery.stale",
            "android.status.recovery",
            "android.sticker.delete.pending",
            "android.sticker.image.tap",
            "android.sticker.pack.downloading",
            "android.sticker.pack.new",
            "android.sticker.pack.quota",
            "android.sticker.pack.waiting",
            "android.update.notice.blocked",
            "android.view.like.pending",
            "apple.identity.recovery",
            "apple.lock.device.credential",
            "apple.lock.no.passcode",
            "apple.network.cancelled",
            "apple.network.row.duplicate",
            "apple.network.row.wrongNetwork",
            "apple.network.row.wrongPeer",
            "apple.notice.blocked",
            "apple.notice.blockedIos",
            "apple.profile.ageUnknown",
            "apple.profile.hiddenNotice",
            "apple.profile.saveBeforePublish",
            "apple.settings.deleting",
            "apple.settings.pending",
            "apple.sticker.pack.quota",
            "apple.view.likePending",
            "desktop.chats.blocked.pending",
            "desktop.chats.deleteQueued",
            "desktop.chats.delivery.pending",
            "desktop.chats.editQueued",
            "desktop.chats.firstNotice",
            "desktop.chats.forwardQueued",
            "desktop.chats.linked",
            "desktop.chats.newDevice",
            "desktop.chats.photoGone",
            "desktop.chats.queued",
            "desktop.chats.state.none",
            "desktop.chats.state.requestSent",
            "desktop.favorites.blocked",
            "desktop.link.done.pending",
            "desktop.linkReview.deviceNotListed",
            "desktop.linkReview.enrollment",
            "desktop.linkReview.reviewRequired",
            "desktop.linkReview.revoked",
            "desktop.network.cancelled",
            "desktop.network.idle",
            "desktop.network.wrong",
            "desktop.node.noNetwork",
            "desktop.node.off",
            "desktop.profile.ageUnknown",
            "desktop.profile.cancelled",
            "desktop.profile.changed",
            "desktop.profile.problem.notAttested",
            "desktop.profile.problem.underage",
            "desktop.profile.publishedPending",
            "desktop.profile.status.hidePending",
            "desktop.recovery.deleting",
            "desktop.recovery.incomplete",
            "desktop.revoked.text",
            "desktop.revoked.title",
            "desktop.search.blocked.pending",
            "desktop.search.partial",
            "desktop.search.rangeReversed",
            "desktop.searchRecovery.pending",
            "desktop.searchRecovery.review",
            "desktop.settings.blocked.pending",
            "desktop.status.recovery",
            "desktop.stickerImage.tap",
            "desktop.stickerPicker.queued",
            "desktop.stickerRequest.downloading",
            "desktop.stickerRequest.new",
            "desktop.stickerRequest.unpublished",
            "desktop.stickerRequest.waiting",
            "desktop.stickers.unknown",
            "desktop.storage.system.locked",
            "desktop.storage.system.noCollection",
            "desktop.storage.system.noKeychain",
            "desktop.view.like.pending",
            "desktop.view.safety.camera.denied",
            "desktop.view.safety.confirm.ownPeer",
            "desktop.view.safety.confirm.unknownPeer",
            "desktop.view.safety.confirm.unpublished",
            "desktop.view.safety.scan.foreign",
            "desktop.view.safety.scan.multiple",
            "shared.app.locked",
            "shared.chat.closedNotice",
            "shared.chat.deleteQueued",
            "shared.chat.editQueued",
            "shared.chat.deviceUnlisted",
            "shared.chat.firstNotice",
            "shared.chat.firstWait",
            "shared.chat.ownUnpublished",
            "shared.chat.pending",
            "shared.chat.queued",
            "shared.chat.requestNotice",
            "shared.chat.unpublished",
            "shared.chats.blockedPending",
            "shared.chats.deleted",
            "shared.device.clock.check",
            "shared.linkReview.unpublished",
            "shared.lock.biometric.none",
            "shared.lock.pin.mismatch",
            "shared.lock.pin.short",
            "shared.lock.pin.wrong",
            "shared.network.row.duplicate",
            "shared.network.row.wrongNetwork",
            "shared.network.row.wrongPeer",
            "shared.owner.code.bad",
            "shared.profile.confirmPublicRequired",
            "shared.profile.hiddenNotice",
            "shared.profile.photoLimit",
            "shared.profile.photoRefused",
            "shared.profile.placeUnknown",
            "shared.profile.proofCancelled",
            "shared.profile.publishBlocked.notAttested",
            "shared.profile.publishBlocked.underage",
            "shared.profile.saveChangesBeforePublish",
            "shared.recovery.damaged",
            "shared.search.idle",
            "shared.search.partial",
            "shared.settings.blocked.none",
            "shared.settings.blockedHint",
            "shared.settings.passed.none",
            "shared.update.notPublished",
            "shared.view.notFound",
        }
        for key, message in messages.items():
            bindings = message["bindings"].values()
            native_keys = [name for platform in bindings for name in platform]
            text = english[key]
            forms = text.values() if isinstance(text, dict) else [text]
            if any(identifier.search(name) for name in [key, *native_keys]):
                candidates.add(key)
            elif any(wording.search(form) for form in forms):
                candidates.add(key)
        self.assertEqual(
            reviewed - candidates, set(), "Stale copy audit exemptions"
        )
        self.assertEqual(
            candidates - reviewed - set(keys),
            set(),
            "Unreviewed copy candidates",
        )
        self.assertEqual(
            set(keys) - (candidates - reviewed),
            set(),
            "Inventory rows outside the reviewed copy candidates",
        )
        for row in rows:
            key = row["key"]
            with self.subTest(key=key):
                self.assertNotIn(None, row)
                self.assertTrue(
                    all(value and value.strip() for value in row.values())
                )
                self.assertIn(row["disposition"], {"compliant", "needs-fix"})
                self.assertIn(key, messages)
                platforms = {
                    "apple" if client in {"ios", "macos"} else client
                    for client in row["client"].split()
                }
                self.assertEqual(platforms, set(messages[key]["bindings"]))

    def test_repository_ui_strings_come_from_catalogues(self) -> None:
        names = [
            *CHECK.CATALOGUES.values(),
            "clients/android/app/src/main/kotlin/com/dyapp/MainActivity.kt",
            "clients/ios/DYApp/ContentView.swift",
            "clients/desktop/ui/index.html",
        ]
        texts = {name: (ROOT / name).read_text() for name in names}
        self.assertEqual(CHECK.i18n_errors(texts), [])


if __name__ == "__main__":
    unittest.main()
