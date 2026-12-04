"""Build Apple apps and run hosted XCTest/XCUITest in approved native CI."""

from __future__ import annotations

import typing

from contextlib import contextmanager, nullcontext
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import socket
import subprocess
import sys
import threading
import time

from apple_test_logs import (
    keep_launch_failure_log,
    keep_log,
    only_launch_assertion_failures,
)
from sticker_media_fixture import sticker_expiry_endpoint


def run(
    arguments: "typing.Sequence[str]",
    log: "Path",
    env: "typing.Mapping[str, str] | None" = None,
    timeout: "float | None" = None,
) -> None:
    try:
        with log.open("w") as output:
            result = subprocess.run(
                arguments,
                stdout=output,
                stderr=subprocess.STDOUT,
                check=False,
                env=env,
                timeout=timeout,
            )
    except subprocess.TimeoutExpired as error:
        raise RuntimeError(
            f"Command timed out after {timeout}s: {arguments}\n{log_tail(log)}"
        ) from error
    if result.returncode:
        # The check wrapper shows only this error, so it carries the log tail.
        raise RuntimeError(
            f"Command failed ({result.returncode}): {arguments}\n"
            f"{log_tail(log)}"
        )


def log_tail(log: Path) -> str:
    with log.open("rb") as output:
        output.seek(max(0, log.stat().st_size - 4096))
        return output.read().decode(errors="replace")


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
    for state in states:
        name = f"ios-profile-share-{language}-{state}"
        png = evidence_file(directory, manifest, name, ".png")
        if not png.read_bytes().startswith(b"\x89PNG\r\n\x1a\n"):
            raise RuntimeError(f"Invalid PNG attachment: {name}")
        geometry = evidence_file(
            directory, manifest, f"{name}-geometry", ".txt"
        )
        receipt = geometry.read_text().rstrip()
        if (
            not receipt.startswith("element=")
            or " viewport=" not in receipt
            or not receipt.endswith(" actualTextSize=accessibility-medium")
        ):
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
    matches = [
        Path(item["exportedFileName"])
        for test in manifest
        for item in test["attachments"]
        if exported_name.fullmatch(item.get("suggestedHumanReadableName", ""))
    ]
    if len(matches) != 1 or matches[0].name != str(matches[0]):
        raise RuntimeError(f"Expected exactly one exported attachment: {name}")
    return directory / matches[0]


def localized_geometry(receipt: bytes, locale: str) -> bool:
    suffix = f" locale={locale}".encode()
    return (
        receipt.startswith(b"element=")
        and b" viewport=" in receipt
        and receipt.rstrip().endswith(
            suffix + b" actualTextSize=accessibility-medium"
        )
    )


def export_search_hide_evidence(
    attachments: Path, result_bundle: Path
) -> dict[str, str]:
    digests = {}
    for language, test in (
        ("en", "testLegacySearchHideRequiresConfirmationAfterDismissal"),
        ("ru", "testLegacySearchHideAtRussianAccessibilityTextSize"),
    ):
        directory = attachments / f"search-hide-{language}"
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
                f"ProfileUITests/{test}()",
            ],
            attachments.parent / f"attachments-search-hide-{language}.log",
        )
        manifest = json.loads((directory / "manifest.json").read_text())
        for state in ("confirmation", "queued"):
            name = f"search-hide-{state}-{language}"
            png = evidence_file(directory, manifest, name, ".png")
            data = png.read_bytes()
            if not data.startswith(b"\x89PNG\r\n\x1a\n"):
                raise RuntimeError(f"Invalid PNG attachment: {name}")
            geometry = evidence_file(
                directory, manifest, f"{name}-geometry", ".txt"
            )
            receipt = geometry.read_bytes()
            locale = "ru_RU" if language == "ru" else "en_US"
            if not localized_geometry(receipt, locale):
                raise RuntimeError(f"Invalid geometry receipt: {name}")
            for attachment, contents in ((png, data), (geometry, receipt)):
                digests[f"{directory.name}/{attachment.name}"] = (
                    hashlib.sha256(contents).hexdigest()
                )
    return digests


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
    attachments: Path, reports: Path, result_bundle: Path
) -> dict[str, str]:
    digests = {}
    for language, suffix in (("en", ""), ("ru", "InRussian")):
        directory = attachments / f"stickers-{language}"
        test = f"testReceivedStickerPackCanBeSavedAndSentBack{suffix}"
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
            reports / f"attachments-stickers-{language}.log",
        )
        manifest = json.loads((directory / "manifest.json").read_text())
        for state in ("saved", "picker", "manager"):
            name = f"sticker-pack-{state}-{language}"
            png = evidence_file(directory, manifest, name, ".png")
            data = png.read_bytes()
            if not data.startswith(b"\x89PNG\r\n\x1a\n"):
                raise RuntimeError(f"Invalid PNG attachment: {name}")
            digests[f"{directory.name}/{png.name}"] = hashlib.sha256(
                data
            ).hexdigest()
            geometry = evidence_file(
                directory, manifest, f"{name}-geometry", ".txt"
            )
            digests[f"{directory.name}/{geometry.name}"] = hashlib.sha256(
                geometry.read_bytes()
            ).hexdigest()
    return digests


def export_persistence_evidence(
    attachments: Path, result_bundle: Path
) -> dict[str, str]:
    digests = {}
    for language, label in (("en", "English"), ("ru", "Russian")):
        locale = {"en": "en_US", "ru": "ru_RU"}[language]
        stem = f"identity-persistence-{language}"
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
                f"LaunchTests/testIdentityPersistenceNoticeIn{label}()",
            ],
            attachments.parent / f"attachments-{stem}.log",
        )
        manifest = json.loads((directory / "manifest.json").read_text())
        identity = ("identity-persistence", "identity-setup")
        network = ("network-setup", "network-invalid-address")
        for prefix in identity + network:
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
        receipt = geometry.read_text().rstrip()
        if (
            not receipt.startswith("element=")
            or " viewport=" not in receipt
            or not receipt.endswith(" actualTextSize=accessibility-medium")
        ):
            raise RuntimeError(f"Invalid geometry attachment: {stem}")
        for path in (png, geometry):
            digests[f"{directory.name}/{path.name}"] = hashlib.sha256(
                path.read_bytes()
            ).hexdigest()
    return digests


def export_media_cache_evidence(
    attachments: Path, reports: Path, result_bundle: Path
) -> dict[str, str]:
    digests = {}
    for language, suffix in (("en", "English"), ("ru", "Russian")):
        directory = attachments / f"media-cache-{language}"
        test_id = f"ChatsUITests/testMediaCacheBudgetAndClearIn{suffix}()"
        command = ["xcrun", "xcresulttool", "export", "attachments"]
        command += ["--path", str(result_bundle)]
        command += ["--output-path", str(directory)]
        run(
            command + ["--test-id", test_id],
            reports / f"attachments-media-cache-{language}.log",
        )
        manifest = json.loads((directory / "manifest.json").read_text())
        policy = f"photo-download-policy-{language}"
        files = {
            f"media-cache-settings-{language}": ".png",
            f"media-cache-confirmation-{language}": ".png",
            policy: ".png",
            f"{policy}-geometry": ".txt",
        }
        for name, ext in files.items():
            path = evidence_file(directory, manifest, name, ext)
            key = f"{directory.name}/{path.name}"
            digests[key] = hashlib.sha256(path.read_bytes()).hexdigest()
    return digests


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
    elif shard not in ("main", "profile"):
        digests.update(
            export_chat_evidence(attachments, reports, result_bundle)
        )
        digests.update(
            export_sticker_evidence(attachments, reports, result_bundle)
        )
        if not isolated:
            digests.update(
                export_media_cache_evidence(
                    attachments, reports, result_bundle
                )
            )
        digests.update(
            export_received_view_evidence(attachments, result_bundle, "ru")
        )
    if (
        not isolated
        and shard != "chats"
        and os.environ.get("DYAPP_IOS_UI_FIXTURES") == "1"
    ):
        if shard != "main":
            digests.update(
                export_search_hide_evidence(attachments, result_bundle)
            )
        if shard != "profile":
            digests.update(
                export_persistence_evidence(attachments, result_bundle)
            )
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


def failed_test_summary(bundle: Path, reports: Path) -> list[str]:
    if not bundle.is_dir():
        return []
    try:
        return read_failed_test_summary(bundle, reports)
    except subprocess.TimeoutExpired:
        return ["XCTest failure summary timed out"]


def read_failed_test_summary(bundle: Path, reports: Path) -> list[str]:
    result = subprocess.run(
        [
            "xcrun",
            "xcresulttool",
            "get",
            "test-results",
            "summary",
            "--path",
            str(bundle),
        ],
        capture_output=True,
        text=True,
        check=False,
        timeout=30,
    )
    if result.returncode:
        return []
    (reports / "summary.json").write_text(result.stdout)
    try:
        issues = json.loads(result.stdout).get("testFailures", [])
    except json.JSONDecodeError:
        return []
    return [
        f"XCTest failure: {issue.get('testName')}: "
        f"{str(issue.get('failureText'))[:600]}"
        for issue in issues[:10]
    ]


def xctest_timeout(deadline: str | None, now: float) -> float:
    limit = 60 * 60
    remaining = limit if deadline is None else min(limit, int(deadline) - now)
    if remaining <= 0:
        raise RuntimeError("iOS CI preparation exhausted the XCTest budget")
    return remaining


def run_apple_tests(
    command: typing.Sequence[str],
    reports: Path,
    result_bundle: Path,
    simulator: str | None,
    deadline: str | None,
    recover: bool,
) -> None:
    test_log = reports / "tests.log"
    try:
        run(command, test_log, timeout=xctest_timeout(deadline, time.time()))
    except RuntimeError:
        if (
            not recover
            or simulator is None
            or not only_launch_assertion_failures(test_log)
        ):
            raise
        keep_launch_failure_log(reports, simulator)
        first = reports / "launch-recovery"
        first.mkdir()
        for path in (
            test_log,
            result_bundle,
            reports / "launch-assertion.log",
        ):
            if path.exists():
                shutil.move(str(path), str(first / path.name))
        run(
            ["xcrun", "simctl", "shutdown", simulator],
            first / "shutdown.log",
            timeout=30,
        )
        run(
            ["xcrun", "simctl", "bootstatus", simulator, "-b"],
            first / "boot.log",
            timeout=180,
        )
        run(command, test_log, timeout=xctest_timeout(deadline, time.time()))


def verify_results(reports: Path, result_bundle: Path, isolated: bool) -> None:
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
    tests = subprocess.check_output(
        [
            "xcrun",
            "xcresulttool",
            "get",
            "test-results",
            "tests",
            "--path",
            str(result_bundle),
        ],
        text=True,
    )
    (reports / "tests.json").write_text(tests)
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
    if shard == "unit":
        return ["-only-testing:DYAppTests"], deadline
    if shard == "profile":
        return [f"-only-testing:{profile}"], deadline
    if shard == "search":
        return [f"-only-testing:{search}"], deadline
    conversations = [f"{chats}/{name}" for name in IOS_CONVERSATION_TESTS]
    if shard == "conversations":
        return [f"-only-testing:{name}" for name in conversations], deadline
    if shard == "chats":
        return [
            f"-only-testing:{chats}",
            f"-skip-testing:{IOS_ISOLATED_TESTS['incoming-profile-view']}",
            *(f"-skip-testing:{name}" for name in conversations),
        ], deadline
    if not deadline:
        return [], None
    deadline = str(int(deadline) - 16 * 60)
    skipped = [f"-skip-testing:{test}" for test in IOS_ISOLATED_TESTS.values()]
    if shard == "main":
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
    if shared and shard in ("chats", "conversations"):
        install_simulator_app(products, reports, simulator)
    return test, simulator, destination


def install_simulator_app(
    products: Path, reports: Path, simulator: str
) -> None:
    (app,) = products.glob("*-iphonesimulator/DYApp.app")
    run(
        ["xcrun", "simctl", "install", simulator, str(app)],
        reports / "warm-install.log",
        timeout=180,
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
                recover=platform == "ios" and not isolated,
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
    evidence_shard = os.environ.get("DYAPP_IOS_SHARD") not in (
        "conversations",
        "search",
        "unit",
    )
    if (
        platform == "ios"
        and evidence_shard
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
    if (
        platform != "ios"
        or isolated
        or os.environ.get("DYAPP_IOS_SHARD")
        in ("main", "chats", "conversations", "search")
        or os.environ.get("DYAPP_IOS_UI_FIXTURES") != "1"
        or not result_bundle.is_dir()
    ):
        return
    try:
        attachments = reports / "attachments"
        attachments.mkdir(exist_ok=True)
        export_search_hide_evidence(attachments, result_bundle)
    except (OSError, RuntimeError, ValueError) as error:
        message = f"Partial iOS evidence export failed: {error}"
        print(message, file=sys.stderr)


if __name__ == "__main__":
    from check_wrapper import wrap

    wrap("apple-tests")
    main()
