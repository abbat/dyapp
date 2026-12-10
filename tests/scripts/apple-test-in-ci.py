"""Build Apple apps and run hosted XCTest/XCUITest in approved native CI."""

from __future__ import annotations

import typing

from contextlib import contextmanager, nullcontext
import hashlib
import json
import math
import os
from pathlib import Path
import re
import shutil
import socket
import subprocess
import sys
import threading
import time

from apple_simulator_bundle import (
    install_simulator_app,
    record_simulator_provenance,
    verify_sticker_fixture_bundle,
)
from apple_test_logs import (
    failed_test_summary,
    keep_launch_failure_log,
    keep_log,
    record_test_inventory,
    run,
    run_apple_tests,
)
from sticker_media_fixture import sticker_expiry_endpoint


def build_local_node(reports: Path) -> None:
    run(
        [
            "cargo",
            "build",
            "--locked",
            "-p",
            "dyapp-bootstrap",
            "--bin",
            "dyappd",
        ],
        reports / "node-build.log",
    )


@contextmanager
def local_node(reports: Path) -> typing.Iterator[tuple[str, str]]:
    """Run loopback dyappd for native UI tests without public peers."""
    shared = os.environ.get("DYAPP_IOS_TEST_PRODUCTS")
    node = str(Path(shared) / "dyappd") if shared else "build/debug/dyappd"
    if not shared:
        build_local_node(reports)
    address = "127.0.0.1:33445"
    storage = reports / "node-storage"
    env = dict(
        os.environ,
        DYAPPD_LISTEN=json.dumps([address]),
        DYAPPD_EXTERNAL=json.dumps([address]),
        DYAPPD_STORAGE_DIR=str(storage),
        DYAPPD_NETWORK_ID_POW_BITS="8",
        DYAPPD_SEARCH_MIN_PROFILE_POW_BITS="4",
        DYAPPD_ROLES='["store", "search", "media"]',
    )
    run(
        [node, "keygen"],
        reports / "node-keygen.log",
        env=env,
        timeout=60,
    )
    peer_id = (storage / "node.id").read_text().strip()
    metadata = {"address": address, "peer_id": peer_id}
    (reports / "node.json").write_text(json.dumps(metadata))
    with (reports / "node.log").open("w") as log:
        server = subprocess.Popen(
            [node],
            env=env,
            stdout=log,
            stderr=subprocess.STDOUT,
        )
    try:
        deadline = time.monotonic() + 30
        while time.monotonic() < deadline:
            if server.poll() is not None:
                break
            try:
                with socket.create_connection(("127.0.0.1", 33445), timeout=1):
                    break
            except OSError:
                time.sleep(0.25)
        else:
            log_tail = (reports / "node.log").read_text()[-4096:]
            raise RuntimeError(f"Local dyappd did not listen: {log_tail}")
        if server.poll() is not None:
            log_tail = (reports / "node.log").read_text()[-4096:]
            raise RuntimeError(f"Local dyappd exited: {log_tail}")
        yield address, peer_id
    finally:
        if server.poll() is None:
            server.terminate()
            try:
                server.wait(timeout=10)
            except subprocess.TimeoutExpired:
                server.kill()
                server.wait(timeout=10)


@contextmanager
def silent_endpoint() -> typing.Iterator[str]:
    """Accept local TCP without answering the peer handshake."""
    listener = socket.socket()
    listener.bind(("127.0.0.1", 33447))
    listener.listen()
    listener.settimeout(0.5)
    stopping = threading.Event()
    clients = []

    def accept_connections() -> None:
        while not stopping.is_set():
            try:
                client, _ = listener.accept()
                clients.append(client)
            except socket.timeout:
                continue
            except OSError:
                break

    worker = threading.Thread(target=accept_connections, daemon=True)
    worker.start()
    try:
        yield "127.0.0.1:33447"
    finally:
        stopping.set()
        listener.close()
        worker.join(timeout=2)
        for client in clients:
            client.close()


def keep_crash_reports(reports: "Path") -> "bool":
    """A crash ends a UI test with just "not running"; its report says why."""
    source = Path.home() / "Library" / "Logs" / "DiagnosticReports"
    kept = False
    for report in source.glob("DYApp*"):
        (reports / "crash-reports").mkdir(exist_ok=True)
        shutil.copy(report, reports / "crash-reports")
        kept = True
    return kept


def validate_ios_attachments(directory: Path, language: str) -> dict[str, str]:
    manifest = json.loads((directory / "manifest.json").read_text())
    digests = {}
    states: tuple[str, ...] = ("empty", "eligible-target", "sent")
    if os.environ.get("DYAPP_IOS_UI_FIXTURES") == "1":
        states += ("sending", "failed")
    locale = {"en": "en_US", "ru": "ru_RU"}[language]
    for state in states:
        name = f"ios-profile-share-{language}-{state}"
        png = evidence_file(directory, manifest, name, ".png")
        if not png.read_bytes().startswith(b"\x89PNG\r\n\x1a\n"):
            raise RuntimeError(f"Invalid PNG attachment: {name}")
        geometry = evidence_file(
            directory, manifest, f"{name}-geometry", ".txt"
        )
        if not localized_geometry(geometry.read_bytes(), locale):
            raise RuntimeError(f"Invalid geometry attachment: {name}")
        for attachment in (png, geometry):
            digests[attachment.name] = hashlib.sha256(
                attachment.read_bytes()
            ).hexdigest()
    return digests


def evidence_file(
    directory: Path,
    manifest: list[dict[str, list[dict[str, str]]]],
    name: str,
    suffix: str,
) -> Path:
    exported_name = re.compile(
        rf"{re.escape(name)}(?:_\d+)*"
        r"(?:_[0-9A-Fa-f]{8}(?:-[0-9A-Fa-f]{4}){3}-[0-9A-Fa-f]{12})?"
        rf"{re.escape(suffix)}"
    )
    items = [item for test in manifest for item in test["attachments"]]
    matches = [
        Path(item["exportedFileName"])
        for item in items
        if exported_name.fullmatch(item.get("suggestedHumanReadableName", ""))
    ]
    if len(matches) != 1 or matches[0].name != str(matches[0]):
        raise RuntimeError(f"Expected exactly one exported attachment: {name}")
    filename = matches[0].name
    if sum(item["exportedFileName"] == filename for item in items) != 1:
        raise RuntimeError(f"Attachment shared between entries: {name}")
    return directory / filename


def localized_geometry(receipt: bytes, locale: str) -> bool:
    suffix = f" locale={locale} actualTextSize=accessibility-medium".encode()
    match = re.fullmatch(
        rb"element=\(([^()]+)\) viewport=\(([^()]+)\)" + re.escape(suffix),
        receipt.rstrip(),
    )
    if match is None:
        return False
    try:
        x, y, width, height = map(float, match[1].split(b","))
        left, top, view_width, view_height = map(float, match[2].split(b","))
    except ValueError:
        return False
    right, bottom = left + view_width, top + view_height
    coordinates = (x, y, width, height, left, top, right, bottom)
    return (
        all(map(math.isfinite, coordinates))
        and 0 < width
        and 0 < height
        and left <= x <= x + width <= right
        and top <= y <= y + height <= bottom
    )


def export_search_hide_evidence(
    attachments: Path, result_bundle: Path
) -> dict[str, str]:
    return export_localized_evidence(
        attachments,
        result_bundle,
        "search-hide",
        (
            "ProfileUITests/"
            "testLegacySearchHideRequiresConfirmationAfterDismissal()",
            "ProfileUITests/"
            "testLegacySearchHideAtRussianAccessibilityTextSize()",
        ),
        ("search-hide-confirmation", "search-hide-queued"),
    )


def export_profile_evidence(
    attachments: Path, result_bundle: Path
) -> dict[str, str]:
    return export_localized_evidence(
        attachments,
        result_bundle,
        "profile",
        (
            "ProfileUITests/testPublishedProfileEvidenceInEnglish()",
            "ProfileUITests/testPublishedProfileEvidenceInRussian()",
        ),
        ("profile-editor", "profile-preview", "profile-published"),
    )


def export_chat_evidence(
    attachments: Path, reports: Path, result_bundle: Path
) -> dict[str, str]:
    digests = {}
    for language, test in (
        ("en", "testSharedProfileOpensFromItsCardAndSharesToAChat"),
        ("ru", "testSharedProfileInRussian"),
    ):
        directory = attachments / language
        run(
            [
                "xcrun",
                "xcresulttool",
                "export",
                "attachments",
                "--path",
                str(result_bundle),
                "--output-path",
                str(directory),
                "--test-id",
                f"ChatsUITests/{test}()",
            ],
            reports / f"attachments-{language}.log",
        )
        digests.update(
            {
                f"{language}/{name}": digest
                for name, digest in validate_ios_attachments(
                    directory, language
                ).items()
            }
        )
    return digests


def export_sticker_evidence(
    attachments: Path, result_bundle: Path
) -> dict[str, str]:
    test = "ChatsUITests/testReceivedStickerPackCanBeSavedAndSentBack"
    return export_localized_evidence(
        attachments,
        result_bundle,
        "stickers",
        (f"{test}()", f"{test}InRussian()"),
        (
            "sticker-media-expired",
            "sticker-pack-waiting",
            "sticker-pack-saved",
            "sticker-pack-picker",
            "sticker-pack-manager",
            "chat-composer-draft",
        ),
    )


def export_localized_evidence(
    attachments: Path,
    result_bundle: Path,
    scope: str,
    tests: tuple[str, str],
    states: tuple[str, ...],
) -> dict[str, str]:
    digests = {}
    for language, test in zip(("en", "ru"), tests, strict=True):
        locale = {"en": "en_US", "ru": "ru_RU"}[language]
        stem = f"{scope}-{language}"
        directory = attachments / stem
        run(
            [
                "xcrun",
                "xcresulttool",
                "export",
                "attachments",
                "--path",
                str(result_bundle),
                "--output-path",
                str(directory),
                "--test-id",
                test,
            ],
            attachments.parent / f"attachments-{stem}.log",
        )
        manifest = json.loads((directory / "manifest.json").read_text())
        for prefix in states:
            state = f"{prefix}-{language}"
            png = evidence_file(directory, manifest, state, ".png")
            geometry = evidence_file(
                directory, manifest, f"{state}-geometry", ".txt"
            )
            image = png.read_bytes()
            if not image.startswith(b"\x89PNG\r\n\x1a\n"):
                raise RuntimeError(f"Invalid PNG attachment: {state}")
            receipt = geometry.read_bytes()
            if not localized_geometry(receipt, locale):
                raise RuntimeError(f"Invalid geometry receipt: {state}")
            digests[f"{stem}/{png.name}"] = hashlib.sha256(image).hexdigest()
            digests[f"{stem}/{geometry.name}"] = hashlib.sha256(
                receipt
            ).hexdigest()
    return digests


def export_persistence_evidence(
    attachments: Path, result_bundle: Path
) -> dict[str, str]:
    return export_localized_evidence(
        attachments,
        result_bundle,
        "identity-persistence",
        (
            "LaunchTests/testIdentityPersistenceNoticeInEnglish()",
            "LaunchTests/testIdentityPersistenceNoticeInRussian()",
        ),
        (
            "identity-persistence",
            "identity-setup",
            "network-setup",
            "network-invalid-address",
            "settings-hub",
            "settings-account",
            "settings-identities",
            "settings-appearance",
            "settings-about",
            "settings-identity-removal",
        ),
    )


def export_received_view_evidence(
    attachments: Path, result_bundle: Path, language: str
) -> dict[str, str]:
    directory = attachments / f"incoming-profile-view-{language}"
    test = (
        "testReceivedViewFromDistinctPeerInRussian"
        if language == "ru"
        else "testReceivedViewFromDistinctPeerWhileSendingDisabled"
    )
    run(
        [
            "xcrun",
            "xcresulttool",
            "export",
            "attachments",
            "--path",
            str(result_bundle),
            "--output-path",
            str(directory),
            "--test-id",
            f"ChatsUITests/{test}()",
        ],
        attachments.parent / f"attachments-incoming-{language}.log",
    )
    manifest = json.loads((directory / "manifest.json").read_text())
    digests = {}
    for state in ("history", "profile"):
        stem = f"incoming-profile-view-{language}-{state}"
        png = evidence_file(directory, manifest, stem, ".png")
        geometry = evidence_file(
            directory, manifest, f"{stem}-geometry", ".txt"
        )
        if not png.read_bytes().startswith(b"\x89PNG\r\n\x1a\n"):
            raise RuntimeError(f"Invalid PNG attachment: {stem}")
        locale = {"en": "en_US", "ru": "ru_RU"}[language]
        if not localized_geometry(geometry.read_bytes(), locale):
            raise RuntimeError(f"Invalid geometry attachment: {stem}")
        for path in (png, geometry):
            digests[f"{directory.name}/{path.name}"] = hashlib.sha256(
                path.read_bytes()
            ).hexdigest()
    return digests


def export_media_cache_evidence(
    attachments: Path, reports: Path, result_bundle: Path
) -> dict[str, str]:
    errors = []
    for language, suffix in (("en", "English"), ("ru", "Russian")):
        directory = attachments / f"media-cache-{language}"
        test_id = f"ChatsUITests/testMediaCacheBudgetAndClearIn{suffix}()"
        command = ["xcrun", "xcresulttool", "export", "attachments"]
        command += ["--path", str(result_bundle)]
        command += ["--output-path", str(directory)]
        try:
            run(
                command + ["--test-id", test_id],
                reports / f"attachments-media-cache-{language}.log",
            )
        except (OSError, RuntimeError) as error:
            errors.append(str(error))
    if errors:
        raise RuntimeError("\n".join(errors))
    digests = {}
    for language, locale in (("en", "en_US"), ("ru", "ru_RU")):
        directory = attachments / f"media-cache-{language}"
        manifest = json.loads((directory / "manifest.json").read_text())
        for state in (
            "media-cache-settings",
            "media-cache-confirmation",
            "photo-download-policy",
            "photo-download-always",
            "photo-download-on-tap",
            "settings-privacy",
            "presence-matches",
            "presence-nobody",
            "settings-notifications",
        ):
            name = f"{state}-{language}"
            png = evidence_file(directory, manifest, name, ".png")
            geometry = evidence_file(
                directory, manifest, f"{name}-geometry", ".txt"
            )
            if not png.read_bytes().startswith(b"\x89PNG\r\n\x1a\n"):
                raise RuntimeError(f"Invalid PNG attachment: {name}")
            if not localized_geometry(geometry.read_bytes(), locale):
                raise RuntimeError(f"Invalid geometry receipt: {name}")
            for attachment in (png, geometry):
                key = f"{directory.name}/{attachment.name}"
                digests[key] = hashlib.sha256(
                    attachment.read_bytes()
                ).hexdigest()
    return digests


def export_main_search_evidence(
    attachments: Path, result_bundle: Path, search: bool
) -> dict[str, str]:
    scope = "search" if search else "app-locked"
    test = (
        "SearchUITests/testSearchScreens"
        if search
        else "AppLockUITests/testLockedScreen"
    )
    states = ("search-form", "search-results") if search else (scope,)
    names = (f"{test}InEnglish()", f"{test}InRussian()")
    return export_localized_evidence(
        attachments, result_bundle, scope, names, states
    )


def export_ios_evidence(
    reports: Path,
    result_bundle: Path,
    apps: list[Path],
    destination: str,
    isolated: str | None = None,
) -> None:
    attachments = reports / "attachments"
    attachments.mkdir(exist_ok=True)
    shard = os.environ.get("DYAPP_IOS_SHARD")
    digests = {}
    if isolated == "incoming-profile-view":
        digests.update(
            export_received_view_evidence(attachments, result_bundle, "en")
        )
    elif shard == "settings":
        digests.update(
            export_media_cache_evidence(attachments, reports, result_bundle)
        )
    elif shard not in ("main", "profile", "search"):
        digests.update(
            export_chat_evidence(attachments, reports, result_bundle)
        )
        digests.update(export_sticker_evidence(attachments, result_bundle))
        if not isolated and shard is None:
            digests.update(
                export_media_cache_evidence(
                    attachments, reports, result_bundle
                )
            )
        digests.update(
            export_received_view_evidence(attachments, result_bundle, "ru")
        )
    if not isolated and os.environ.get("DYAPP_IOS_UI_FIXTURES") == "1":
        if shard in (None, "profile"):
            digests.update(
                export_search_hide_evidence(attachments, result_bundle)
            )
            digests.update(export_profile_evidence(attachments, result_bundle))
        if shard in (None, "main", "search"):
            digests.update(
                export_main_search_evidence(
                    attachments, result_bundle, shard == "search"
                )
            )
        if shard in (None, "main"):
            digests.update(
                export_persistence_evidence(attachments, result_bundle)
            )
            digests.update(
                export_localized_evidence(
                    attachments,
                    result_bundle,
                    "settings-devices",
                    (
                        "DeviceLinkUITests/testReceiveReviewInEnglish()",
                        "DeviceLinkUITests/testReceiveReviewInRussian()",
                    ),
                    (
                        "link-review-compare",
                        "link-review-preview",
                        "link-review-saved",
                        "settings-devices-linked",
                        "settings-devices-revoked",
                    ),
                )
            )
    record_simulator_provenance(attachments, apps, destination, digests)


def verify_results(reports: Path, result_bundle: Path, isolated: bool) -> None:
    record_test_inventory(reports, result_bundle)
    summary = subprocess.check_output(
        [
            "xcrun",
            "xcresulttool",
            "get",
            "test-results",
            "summary",
            "--path",
            str(result_bundle),
        ],
        text=True,
    )
    (reports / "summary.json").write_text(summary)
    run(
        [
            "python3",
            "tests/scripts/check-apple-results.py",
            str(reports / "summary.json"),
            *(["--single"] if isolated else []),
        ],
        reports / "inventory.log",
    )
    run(
        [
            "python3",
            "tests/scripts/check-flaky.py",
            "--raw",
            str(reports / "tests.json"),
        ],
        reports / "flaky.log",
    )


IOS_CONVERSATION_TESTS = (
    "testForwardedTextAndPhotoReachAnIndependentChat",
    "testLikeBackFromLikedYouMatchesAndMessageOpensTheChat",
    "testLinkDestinationsInEnglish",
    "testLinkDestinationsInRussian",
    "testPeerRequestRepliesEditsClearsAndBlocks",
    "testSavedStickerFileImportSurvivesRelaunch",
)
IOS_ALTERED_LINK_TEST = (
    "DYAppUITests/LaunchTests/"
    "testLinkOwnerRejectsAlteredInvitationBeforeConfirmation"
)

IOS_ISOLATED_TESTS = {
    "first-run-receive": (
        "DYAppUITests/LaunchTests/testFirstRunReceiveOpensNetworkSetup"
    ),
    "incoming-profile-view": (
        "DYAppUITests/ChatsUITests/"
        "testReceivedViewFromDistinctPeerWhileSendingDisabled"
    ),
}


def test_selection(
    platform: str, isolated: str | None
) -> tuple[list[str], str | None]:
    deadline = os.environ.get("DYAPP_IOS_TEST_DEADLINE")
    if platform != "ios":
        return [], deadline
    if isolated:
        return [f"-only-testing:{IOS_ISOLATED_TESTS[isolated]}"], deadline
    shard = os.environ.get("DYAPP_IOS_SHARD")
    chats = "DYAppUITests/ChatsUITests"
    profile = "DYAppUITests/ProfileUITests"
    search = "DYAppUITests/SearchUITests"
    settings = [
        f"{chats}/testMediaCacheBudgetAndClearIn{language}"
        for language in ("English", "Russian")
    ]
    persistence = f"{chats}/testPhotoDownloadPolicySurvivesRelaunch"
    selections = {
        "settings": (*settings, persistence),
        "unit": ("DYAppTests",),
        "profile": (profile,),
        "search": (search,),
    }
    if shard in selections:
        return [
            f"-only-testing:{name}" for name in selections[shard]
        ], deadline
    conversations = [f"{chats}/{name}" for name in IOS_CONVERSATION_TESTS]
    if shard == "conversations":
        return [
            f"-only-testing:{name}"
            for name in (*conversations, IOS_ALTERED_LINK_TEST)
        ], deadline
    if shard == "chats":
        return [
            f"-only-testing:{chats}",
            f"-skip-testing:{IOS_ISOLATED_TESTS['incoming-profile-view']}",
            *(f"-skip-testing:{name}" for name in (*settings, persistence)),
            *(f"-skip-testing:{name}" for name in conversations),
        ], deadline
    if not deadline:
        return [], None
    deadline = str(int(deadline) - 16 * 60)
    skipped = [f"-skip-testing:{test}" for test in IOS_ISOLATED_TESTS.values()]
    if shard == "main":
        skipped.extend(
            f"-skip-testing:{name}"
            for name in (IOS_ALTERED_LINK_TEST, persistence)
        )
        skipped.extend(
            f"-skip-testing:{suite}"
            for suite in (chats, profile, search, "DYAppTests")
        )
    return skipped, deadline


def ios_destination() -> tuple[str, str]:
    devices = json.loads(
        subprocess.check_output(
            ["xcrun", "simctl", "list", "devices", "available", "--json"],
            text=True,
        )
    )
    candidates = [
        device
        for runtime, values in devices["devices"].items()
        if ".iOS-" in runtime
        for device in values
        if device.get("isAvailable")
        if device["name"].startswith("iPhone")
    ]
    if not candidates:
        raise RuntimeError(
            "No available iPhone simulator; required suite cannot skip"
        )
    device = sorted(candidates, key=lambda item: item["name"])[0]
    simulator = device["udid"]
    destination = (
        f"platform=iOS Simulator,id={simulator},arch={os.uname().machine}"
    )
    return simulator, destination


def prepare_ios(
    common: list[str],
    reports: Path,
    products: Path,
    shared: str | None,
    isolated: str | None,
) -> tuple[list[str], str, str] | None:
    # The simulator needs an ad-hoc signature to use the Keychain.
    test = common + ["CODE_SIGNING_ALLOWED=YES", "CODE_SIGN_IDENTITY=-"]
    if not isolated and not shared:
        run(
            common
            + [
                "CODE_SIGNING_ALLOWED=NO",
                "-destination",
                "generic/platform=iOS",
                "build",
            ],
            reports / "device-build.log",
        )
    if os.environ.get("DYAPP_IOS_BUILD_ONLY") == "1":
        run(
            test
            + [
                "-destination",
                "generic/platform=iOS Simulator",
                "build-for-testing",
            ],
            reports / "simulator-build.log",
        )
        if os.environ.get("DYAPP_IOS_UI_FIXTURES") == "1":
            verify_sticker_fixture_bundle(products)
        build_local_node(reports)
        shutil.copy2("build/debug/dyappd", products)
        return None
    if shared:
        manifests = list(products.glob("*.xctestrun"))
        if len(manifests) != 1:
            raise RuntimeError("Expected one shared iOS XCTest manifest")
        test = ["xcodebuild", "-xctestrun", str(manifests[0])]
    simulator, destination = ios_destination()
    run(
        ["xcrun", "simctl", "bootstatus", simulator, "-b"],
        reports / "simulator-boot.log",
        timeout=180,
    )
    shard = os.environ.get("DYAPP_IOS_SHARD")
    if shared and shard == "main":
        configure_simulator_languages(simulator, reports)
    if shared and shard in ("chats", "conversations", "settings"):
        install_simulator_app(products, reports, simulator)
    return test, simulator, destination


def configure_simulator_languages(simulator: str, reports: Path) -> None:
    # iOS Settings exposes app language with multiple preferred languages.
    defaults = ["xcrun", "simctl", "spawn", simulator, "defaults"]
    domain_key = ["NSGlobalDomain", "AppleLanguages"]
    run(
        [*defaults, "write", *domain_key, "-array", "en", "ru"],
        reports / "simulator-languages.log",
        timeout=120,
    )
    readback = reports / "simulator-languages-readback.log"
    run([*defaults, "read", *domain_key], readback, timeout=120)
    languages = readback.read_text().strip().strip("()").split(",")
    if [language.strip().strip('"') for language in languages] != ["en", "ru"]:
        raise RuntimeError(
            f"Simulator preferred languages did not persist: {languages}"
        )


def main() -> None:
    if os.environ.get("GITHUB_ACTIONS") != "true":
        raise RuntimeError("Native Apple tests require approved macOS CI")
    platform = os.environ["APP_PLATFORM"]
    if platform not in ("ios", "macos"):
        raise ValueError(f"Unsupported Apple platform: {platform}")
    isolated = os.environ.get("DYAPP_IOS_ISOLATED_TEST")
    root = Path(os.environ["RUNNER_TEMP"]) / "apple-results"
    reports = root / isolated if isolated else root
    reports.mkdir(parents=True, exist_ok=True)
    os.environ["DYAPP_CHECK_LOG_DIR"] = str(reports / "check-output")
    derived = root / "DerivedData"
    common = [
        "xcodebuild",
        "-project",
        f"clients/{platform}/DYApp.xcodeproj",
        "-scheme",
        "DYApp",
        "-derivedDataPath",
        str(derived),
    ]
    if platform == "ios" and os.environ.get("DYAPP_IOS_UI_FIXTURES") == "1":
        common.append("OTHER_SWIFT_FLAGS=$(inherited) -DIOS_UI_FIXTURES")
    unsigned = ["CODE_SIGNING_ALLOWED=NO"]
    build = common + unsigned
    test = build
    simulator = None
    run(["xcodebuild", "-version"], reports / "xcode-version.txt")
    shared = os.environ.get("DYAPP_IOS_TEST_PRODUCTS")
    products = Path(shared) if shared else derived / "Build" / "Products"
    if platform == "ios":
        prepared = prepare_ios(common, reports, products, shared, isolated)
        if prepared is None:
            return
        test, simulator, destination = prepared
    else:
        run(
            build
            + [
                "-destination",
                "generic/platform=macOS",
                "ARCHS=arm64 x86_64",
                "ONLY_ACTIVE_ARCH=NO",
                "build",
            ],
            reports / "universal-build.log",
        )
        destination = f"platform=macOS,arch={os.uname().machine}"
    result_bundle = reports / f"{platform}.xcresult"
    selection, deadline = test_selection(platform, isolated)
    retries = (
        []
        if isolated
        else ["-retry-tests-on-failure", "-test-iterations", "3"]
    )
    offline_fixture = (
        silent_endpoint()
        if platform == "ios"
        and not isolated
        and os.environ.get("DYAPP_IOS_SHARD") != "chats"
        else nullcontext()
    )
    sticker_fixture = (
        sticker_expiry_endpoint(reports / "node-storage")
        if platform == "ios"
        else nullcontext()
    )
    try:
        with local_node(reports), offline_fixture, sticker_fixture:
            # Ends before the job's limit, which would skip the upload of
            # everything that says why the tests ran so long.
            command = (
                test
                + selection
                + retries
                + [
                    "-destination",
                    destination,
                    "-parallel-testing-enabled",
                    "NO",
                    # One wedged test must fail alone, or it takes all
                    # of the time limit below and no results are left.
                    "-test-timeouts-enabled",
                    "YES",
                    "-default-test-execution-time-allowance",
                    "600",
                    "-maximum-test-execution-time-allowance",
                    "600",
                    "-resultBundlePath",
                    str(result_bundle),
                    "test-without-building" if shared else "test",
                ]
            )
            run_apple_tests(
                command,
                reports,
                result_bundle,
                simulator,
                deadline,
                recover=platform == "ios",
            )
    except RuntimeError as error:
        failures = failed_test_summary(result_bundle, reports)
        keep_launch_failure_log(reports, simulator)
        export_partial_ios_evidence(
            reports, result_bundle, bool(isolated), platform
        )
        raise RuntimeError("\n".join([*failures, str(error)])) from error
    finally:
        # Native fixture NSLog reaches neither tests.log nor the xcresult.
        keep_log(
            reports,
            simulator,
            "chat-peer.log",
            'eventMessage CONTAINS "ChatTestPeer" OR '
            'eventMessage BEGINSWITH "LinkReceive "',
            window="10m" if isolated else "3h",
        )
        # A crash report lacks an uncaught exception's reason; the log has it.
        if keep_crash_reports(reports):
            keep_log(
                reports,
                simulator,
                "app-errors.log",
                'process == "DYApp" AND (messageType == error OR '
                "messageType == fault OR "
                'eventMessage CONTAINS[c] "exception")',
            )
    verify_results_with_evidence(
        reports, result_bundle, bool(isolated), platform
    )
    record_products(
        products, reports, result_bundle, destination, isolated, platform
    )


def record_products(
    products: Path,
    reports: Path,
    result_bundle: Path,
    destination: str,
    isolated: str | None,
    platform: str,
) -> None:
    apps = list(products.glob("*/DYApp.app"))
    if not apps:
        raise RuntimeError("Application artifact missing")
    (reports / "artifacts.json").write_text(
        json.dumps([str(path) for path in apps])
    )
    shard = os.environ.get("DYAPP_IOS_SHARD")
    if (
        platform == "ios"
        and shard not in ("conversations", "unit")
        and isolated in (None, "incoming-profile-view")
    ):
        export_ios_evidence(
            reports, result_bundle, apps, destination, isolated
        )
    print(f"{platform}: application artifacts and native tests verified")


def verify_results_with_evidence(
    reports: Path, result_bundle: Path, isolated: bool, platform: str
) -> None:
    try:
        verify_results(reports, result_bundle, isolated)
    except (RuntimeError, subprocess.CalledProcessError):
        export_partial_ios_evidence(reports, result_bundle, isolated, platform)
        raise


def export_partial_ios_evidence(
    reports: Path, result_bundle: Path, isolated: bool, platform: str
) -> None:
    shard = os.environ.get("DYAPP_IOS_SHARD")
    if (
        platform != "ios"
        or isolated
        or shard in ("main", "conversations", "search", "unit")
        or os.environ.get("DYAPP_IOS_UI_FIXTURES") != "1"
        or not result_bundle.is_dir()
    ):
        return
    try:
        attachments = reports / "attachments"
        attachments.mkdir(exist_ok=True)
    except OSError as error:
        print(
            f"Partial iOS evidence directory unavailable: {error}",
            file=sys.stderr,
        )
        return
    if shard == "settings":
        retain_ios_diagnostic(
            export_media_cache_evidence, attachments, reports, result_bundle
        )
    elif shard == "chats":
        retain_ios_diagnostic(
            export_chat_evidence, attachments, reports, result_bundle
        )
        retain_ios_diagnostic(
            export_sticker_evidence, attachments, result_bundle
        )
        retain_ios_diagnostic(
            export_received_view_evidence, attachments, result_bundle, "ru"
        )
    else:
        retain_ios_diagnostic(
            export_search_hide_evidence, attachments, result_bundle
        )
        retain_ios_diagnostic(export_profile_evidence, attachments, result_bundle)


def retain_ios_diagnostic(
    export: typing.Callable[..., object], *args: object
) -> None:
    try:
        export(*args)
    except (
        OSError,
        RuntimeError,
        ValueError,
        subprocess.SubprocessError,
    ) as error:
        message = f"Partial iOS evidence export failed: {error}"
        print(message, file=sys.stderr)


if __name__ == "__main__":
    from check_wrapper import wrap

    wrap("apple-tests")
    main()
