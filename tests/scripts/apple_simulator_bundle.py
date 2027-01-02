"""Check and install the iOS simulator app used by native CI."""

import hashlib
import json
import math
import os
import plistlib
from pathlib import Path
import re
import subprocess

from apple_test_logs import reboot_simulator, run


PROFILE_CAPTURE_STATES = (
    "profile-editor",
    "profile-preview",
    "profile-published",
    "profile-photos",
    "profile-withdrawal-refused",
)

IDENTITY_CAPTURE_STATES = (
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
    "identity-recovery",
)

CONTACT_TEST = "ChatsUITests/testVerifiedMarkUpdatesChatListAndCanBeRemoved"

DEVICE_NOTICE_TEST = (
    "ChatsUITests/testRealDevicePublicationRaisesOneNoticeAndClearsTheMark"
)

FORWARD_TEST = "testForwardedTextAndPhotoReachAnIndependentChat"
FORWARD_TESTS = (FORWARD_TEST, f"{FORWARD_TEST}InRussian")
FORWARD_CAPTURE_GROUP = "chat-forwarding"
STICKER_IMPORT_TEST = "testSavedStickerFileImportSurvivesRelaunch"

IOS_CONVERSATION_TESTS = (
    *FORWARD_TESTS,
    "testLikeBackFromLikedYouMatchesAndMessageOpensTheChat",
    "testLinkDestinationsInEnglish",
    "testLinkDestinationsInRussian",
    "testPeerRequestRepliesEditsClearsAndBlocks",
    "testChatActionsEvidenceInEnglish",
    "testChatActionsEvidenceInRussian",
    "testPrivateProfileEvidenceInEnglish",
    "testPrivateProfileEvidenceInRussian",
    STICKER_IMPORT_TEST,
    f"{STICKER_IMPORT_TEST}InRussian",
    "testForgettingSharedPacksRefusesOnlyTheSelectedContactsLateRequest",
)
IOS_ALTERED_LINK_TEST = (
    "DYAppUITests/LaunchTests/"
    "testLinkOwnerRejectsAlteredInvitationBeforeConfirmation"
)
IOS_ACCESSIBILITY_CAPTION_TEST = (
    "DYAppUITests/AccessibilityAuditFixtureTests/"
    "testNativeAuditorAcceptsWrappedCaptions"
)

IOS_ISOLATED_TESTS = {
    "first-run-receive": (
        "DYAppUITests/LaunchTests/testFirstRunReceiveOpensNetworkSetup"
    ),
    "incoming-profile-view": (
        "DYAppUITests/ChatsUITests/"
        "testReceivedViewFromDistinctPeerWhileSendingDisabled"
    ),
    "startup-budget": (
        "DYAppUITests/StartupBudgetTests/testColdReleaseLaunchBudget"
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
    launch = "DYAppUITests/LaunchTests"
    if shard == "launch":
        first_receive = IOS_ISOLATED_TESTS["first-run-receive"]
        return [
            f"-only-testing:{launch}",
            f"-skip-testing:{first_receive}",
            f"-skip-testing:{IOS_ALTERED_LINK_TEST}",
        ], deadline
    settings = [
        f"{chats}/testMediaCacheBudgetAndClearIn{language}"
        for language in ("English", "Russian")
    ]
    persistence = f"{chats}/testPhotoDownloadPolicySurvivesRelaunch"
    selections = {
        "settings": (*settings, persistence, IOS_ACCESSIBILITY_CAPTION_TEST),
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
            for name in (
                IOS_ALTERED_LINK_TEST,
                persistence,
                IOS_ACCESSIBILITY_CAPTION_TEST,
            )
        )
        skipped.extend(
            f"-skip-testing:{suite}"
            for suite in (chats, profile, search, launch, "DYAppTests")
        )
    return skipped, deadline


CHAT_CAPTURE_GROUPS = {
    "contact-new-device": (
        (f"{DEVICE_NOTICE_TEST}()", f"{DEVICE_NOTICE_TEST}InRussian()"),
        ("contact-new-device-notice", "contact-new-device-ack"),
    ),
    "contact-verification": (
        (f"{CONTACT_TEST}()", f"{CONTACT_TEST}InRussian()"),
        (
            "contact-comparison",
            "contact-comparison-guidance",
            "contact-verified",
            "contact-unverified",
        ),
    ),
    "client-diagnostics": (
        (
            "ChatsUITests/testClientDiagnosticsInEnglish()",
            "ChatsUITests/testClientDiagnosticsInRussian()",
        ),
        ("client-diagnostics",),
    ),
}


CONVERSATION_CAPTURE_GROUPS = {
    "chat-actions": (
        (
            "ChatsUITests/testChatActionsEvidenceInEnglish()",
            "ChatsUITests/testChatActionsEvidenceInRussian()",
        ),
        (
            "chat-actions-named-muted",
            "chat-actions-cleared",
            "chat-actions-blocked",
        ),
    ),
    "private-profile": (
        (
            "ChatsUITests/testPrivateProfileEvidenceInEnglish()",
            "ChatsUITests/testPrivateProfileEvidenceInRussian()",
        ),
        (
            "private-profile-saved",
            "private-profile-empty",
            "private-profile-note",
            "private-profile-match",
        ),
    ),
    "sticker-import": (
        (
            f"ChatsUITests/{STICKER_IMPORT_TEST}()",
            f"ChatsUITests/{STICKER_IMPORT_TEST}InRussian()",
        ),
        ("sticker-import-saved", "sticker-import-unconfirmed"),
    ),
    "chat-link-hosts": (
        (
            "ChatsUITests/testLinkDestinationsInEnglish()",
            "ChatsUITests/testLinkDestinationsInRussian()",
        ),
        ("chat-link-hosts",),
    ),
    FORWARD_CAPTURE_GROUP: (
        (
            f"ChatsUITests/{FORWARD_TESTS[0]}()",
            f"ChatsUITests/{FORWARD_TESTS[1]}()",
        ),
        (
            "chat-photo-original",
            "chat-forwarding-picker",
            "chat-forwarding-destination",
            "chat-forwarding-destination-photo",
        ),
    ),
}


def rect_bounds(value: bytes) -> tuple[float, float, float, float]:
    x, y, width, height = map(float, value.split(b","))
    bounds = (x, y, x + width, y + height)
    if not all(map(math.isfinite, bounds)) or width <= 0 or height <= 0:
        raise ValueError("Invalid rectangle")
    return bounds


def next_up(value: float) -> float:
    return math.nextafter(math.nextafter(value, math.inf), math.inf)


def next_down(value: float) -> float:
    return math.nextafter(math.nextafter(value, -math.inf), -math.inf)


def contains(
    area: tuple[float, float, float, float],
    item: tuple[float, float, float, float],
) -> bool:
    left, top, right, bottom = area
    x, y, end_x, end_y = item
    # Independent native coordinate sums can differ by two ULPs
    # at the shared edge.
    return (
        left <= next_up(x) <= right
        and top <= next_up(y) <= bottom
        and left <= next_down(end_x) <= right
        and top <= next_down(end_y) <= bottom
    )


def localized_geometry(
    receipt: bytes, locale: str, *, composer: bool = False
) -> bool:
    suffix = f" locale={locale} actualTextSize=accessibility-medium".encode()
    fields = rb"element=\(([^()]+)\) viewport=\(([^()]+)\)"
    if composer:
        fields += (
            rb" input=\(([^()]+)\) send=\(([^()]+)\) keyboard=\(([^()]+)\)"
        )
    match = re.fullmatch(
        fields + re.escape(suffix),
        receipt.rstrip(),
    )
    if match is None:
        return False
    try:
        element, viewport = (rect_bounds(match[index]) for index in (1, 2))
        if not contains(viewport, element):
            return False
        if not composer:
            return True
        field, send, keyboard = (
            rect_bounds(match[index]) for index in (3, 4, 5)
        )
        return (
            contains(element, field)
            and contains(element, send)
            and viewport[3] <= keyboard[1]
        )
    except ValueError:
        return False


def record_startup_report(
    reports: Path,
    products: Path,
    simulator: str | None,
    isolated: str | None,
) -> None:
    if isolated != "startup-budget":
        return
    if simulator is None:
        raise RuntimeError("Cold-start measurement requires an iOS simulator")
    binaries = list(products.glob("Release-iphonesimulator/DYApp.app/DYApp"))
    if len(binaries) != 1:
        raise RuntimeError("Expected one measured Release iOS application")
    source = subprocess.check_output(
        ["git", "rev-parse", "HEAD"], text=True
    ).strip()
    if source != os.environ["GITHUB_SHA"]:
        raise RuntimeError(
            "Measured iOS checkout differs from the CI source commit"
        )
    devices = json.loads(
        subprocess.check_output(
            ["xcrun", "simctl", "list", "devices", "available", "--json"],
            text=True,
        )
    )
    runtimes = [
        runtime
        for runtime, values in devices["devices"].items()
        if any(device["udid"] == simulator for device in values)
    ]
    if len(runtimes) != 1:
        raise RuntimeError("Measured iOS simulator runtime is not unique")
    with binaries[0].open("rb") as binary:
        build = hashlib.file_digest(binary, "sha256").hexdigest()
    fixture = "ios-existing-local-identity-v1"
    report = {
        "platform": "ios",
        "source_sha": source,
        "configuration": "Release",
        "build_sha256": build,
        "fixture_sha256": hashlib.sha256(fixture.encode()).hexdigest(),
        "runner": os.environ["RUNNER_NAME"],
        "runtime": runtimes[0],
        "profile": "ios-simulator-arm64-release-existing-local-id",
        "samples": json.loads((reports / "samples.json").read_text()),
    }
    (reports / "cold-start-ios.json").write_text(
        json.dumps(report, sort_keys=True)
    )


def record_simulator_provenance(
    attachments: Path,
    apps: list[Path],
    destination: str,
    digests: dict[str, str],
) -> None:
    binaries = [
        app / "DYApp"
        for app in apps
        if app.parent.name.endswith("-iphonesimulator")
    ]
    if len(binaries) != 1:
        raise RuntimeError("Expected one tested iOS simulator application")
    with binaries[0].open("rb") as binary:
        binary_sha256 = hashlib.file_digest(binary, "sha256").hexdigest()
    source = subprocess.check_output(
        ["git", "rev-parse", "HEAD"], text=True
    ).strip()
    if source != os.environ["GITHUB_SHA"]:
        raise RuntimeError(
            "Tested iOS checkout differs from the CI source commit"
        )
    (attachments / "provenance.json").write_text(
        json.dumps(
            {
                "source": source,
                "binary_sha256": binary_sha256,
                "destination": destination,
                "attachment_sha256": digests,
            }
        )
    )


def simulator_app(products: Path) -> Path:
    configuration = (
        "Release"
        if os.environ.get("DYAPP_IOS_ISOLATED_TEST") == "startup-budget"
        else "Debug"
    )
    app = products / f"{configuration}-iphonesimulator" / "DYApp.app"
    if not app.is_dir():
        candidates = list(products.glob("*-iphonesimulator/DYApp.app"))
        raise RuntimeError(f"Expected {app}; candidates: {candidates}")
    return app


def verify_sticker_fixture_bundle(products: Path) -> None:
    app = simulator_app(products)
    metadata = plistlib.loads((app / "Info.plist").read_bytes())
    for key in ("UIFileSharingEnabled", "LSSupportsOpeningDocumentsInPlace"):
        if metadata.get(key) is not True:
            raise RuntimeError(
                f"iOS sticker fixture requires Boolean true for {key}"
            )


def install_simulator_app(
    products: Path, reports: Path, simulator: str
) -> None:
    app = simulator_app(products)
    command = ["xcrun", "simctl", "install", simulator, str(app)]
    try:
        run(command, reports / "warm-install.log", timeout=180)
    except RuntimeError as error:
        if not isinstance(error.__cause__, subprocess.TimeoutExpired):
            raise
        recovery = reports / "warm-install-recovery"
        recovery.mkdir()
        reboot_simulator(simulator, recovery)
        run(command, recovery / "install.log", timeout=180)
