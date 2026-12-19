"""Native process, profile and media probes for desktop smoke."""

from __future__ import annotations

from collections.abc import Callable, Mapping, Sequence
from typing import TYPE_CHECKING

import contextlib
import hashlib
from itertools import product
from concurrent.futures import ThreadPoolExecutor
import json
import os
from pathlib import Path
import re
from queue import Empty, Queue
import signal
import socket
import sqlite3
import subprocess
import sys
import tempfile
from threading import Thread
import time


if TYPE_CHECKING:
    import desktop_contracts as dc


def media_cache(
    case: dc.CaseRunner,
    profile: Path,
    flags: Sequence[str],
    peer_id: str,
    contact: str,
) -> None:
    def run_step(name: str) -> None:
        if (
            case(
                name,
                [*flags, f"--ui-test-step=peer:{name}:{contact}"],
                profile,
            )
            != peer_id
        ):
            raise RuntimeError("Media cache smoke changed the active identity")

    run_step("media-cache-configure")
    slot = (profile / "active-profile").read_text().strip()
    originals = profile / "profiles" / slot / "originals"
    originals.mkdir(exist_ok=True)
    cached = originals / "native-cache-fixture"
    cached.write_bytes(b"cached original")
    run_step("media-cache-clear")
    if cached.exists():
        raise RuntimeError("Confirmed clear did not remove the cached file")
    run_step("media-cache-reopen")


def sticker_packs(
    case: dc.CaseRunner,
    profile: str | Path,
    mode: str,
    flags: Sequence[str],
    peer_id: str,
) -> None:
    for step in ("import", "restart"):
        reopened = case(
            f"{mode}-sticker-{step}",
            [*flags, f"--ui-test-step=sticker-{step}"],
            profile,
        )
        if reopened != peer_id:
            raise RuntimeError("sticker smoke changed the active identity")
    if mode == "file":
        root = Path(profile)
        slot = (root / "active-profile").read_text().strip()
        key = root / "profiles" / slot / "seal.key"
        held = key.with_suffix(".held")
        key.rename(held)
        try:
            reopened = case(
                "file-sticker-missing-key",
                [*flags, "--ui-test-step=sticker-missing-key"],
                profile,
            )
            if reopened != peer_id:
                raise RuntimeError("Missing-key smoke changed identity")
            if key.exists():
                raise RuntimeError(
                    "sticker smoke regenerated a missing sealing key"
                )
        finally:
            if not key.exists():
                held.rename(key)
        reopened = case(
            "file-sticker-restored-key",
            [*flags, "--ui-test-step=sticker-restart"],
            profile,
        )
        if reopened != peer_id:
            raise RuntimeError("restored-key smoke changed the identity")


def russian_sticker_packs(case: dc.CaseRunner, reports: Path) -> None:
    if sys.platform == "win32":
        with tempfile.TemporaryDirectory(dir=reports) as profile:
            flags = ["--ui-test-file", "--ui-test-ru"]
            peer_id = case("ru-sticker-create", flags, profile)
            for step in ("import", "restart"):
                reopened = case(
                    f"ru-sticker-{step}",
                    [*flags, f"--ui-test-step=sticker-{step}"],
                    profile,
                )
                if reopened != peer_id:
                    raise RuntimeError("Russian sticker identity changed")


def forward_exchange(
    case: dc.CaseRunner,
    reports: Path,
    seed: str,
    source: tuple[str | Path, str],
    forwarder: tuple[str | Path, str],
    file: Sequence[str],
) -> None:
    target = Path(tempfile.mkdtemp(prefix="forward-peer-", dir=reports))
    target_id = case("forward-create", file, target)
    if not target_id or target_id in {source[1], forwarder[1]}:
        raise RuntimeError("forward target must be a distinct identity")
    connected_id = case(
        "forward-connect", [*file, f"--ui-test-step=connect:{seed}"], target
    )
    published_id = case(
        "forward-publish",
        [*file, "--ui-test-step=profile-publish-photo"],
        target,
        timeout=180,
    )
    if connected_id != target_id or published_id != target_id:
        raise RuntimeError("forwarding destination changed its Peer ID")
    for root, peer, step in (
        (target, forwarder[1], "chat-first"),
        (source[0], target_id, "chat-reply"),
        (source[0], source[1], "forward-send"),
        (target, forwarder[1], "forward-received"),
    ):
        case(
            f"peers-{step}",
            [*file, f"--ui-test-step=peer:{step}:{peer}"],
            root,
            timeout=180,
        )


def isolated_peer_launcher() -> Sequence[str]:
    return ["dbus-run-session", "--"] if sys.platform == "linux" else ()


def sticker_peer_environment() -> Mapping[str, str]:
    """Keep overlapping WebView2 renderers and test deadlines active."""
    if sys.platform != "win32":
        return {}
    return {
        "WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS": (
            "--disable-background-timer-throttling "
            "--disable-backgrounding-occluded-windows "
            "--disable-renderer-backgrounding"
        )
    }


def sticker_exchange(
    case: dc.CaseRunner,
    sender: tuple[str | Path, str],
    recipient: tuple[str | Path, str],
    file: Sequence[str],
) -> None:
    """Keep the restarted sender alive until the saved-pack reply arrives."""
    with ThreadPoolExecutor(1) as pool:
        answer = pool.submit(
            case,
            "peers-sticker-answer",
            [*file, f"--ui-test-step=peer:sticker-answer:{sender[1]}"],
            sender[0],
            timeout=180,
            launcher=isolated_peer_launcher(),
            extra_env=sticker_peer_environment(),
        )
        case(
            "peers-sticker-save-reply",
            [*file, f"--ui-test-step=peer:sticker-save-reply:{recipient[1]}"],
            recipient[0],
            timeout=180,
            extra_env=sticker_peer_environment(),
        )
        answer.result()


def contact_notice(
    case: dc.CaseRunner,
    observer: tuple[str | Path, str],
    file: Sequence[str],
    contact: str,
    step: str,
) -> None:
    root, expected = observer
    flags = [*file, f"--ui-test-step=peer:{step}:{contact}"]
    if case(step, flags, root, timeout=180) != expected:
        raise RuntimeError(f"{step} reopened another identity")


def linked(
    case: dc.CaseRunner,
    reports: Path,
    target: tuple[str | Path, str],
    seed: str,
    file: Sequence[str],
    observer: tuple[str | Path, str] | None = None,
) -> None:
    """Link and revoke a device, optionally checking the contact notice."""
    owner, owner_id = target
    if observer:
        contact_notice(
            case, observer, file, owner_id, "device-notice-baseline"
        )
    with tempfile.TemporaryDirectory(dir=reports) as fresh_name:
        fresh = Path(fresh_name)
        written = fresh / "link-code"
        with ThreadPoolExecutor(1) as pool:
            joined = pool.submit(
                case,
                "link-wait",
                [*file, f"--ui-test-step=link-wait:{seed}"],
                fresh,
                timeout=180,
                launcher=isolated_peer_launcher(),
            )
            code = ""
            while not code and not joined.done():
                code = written.read_text() if written.is_file() else ""
                time.sleep(0.5)
            if code:
                case(
                    "link-send",
                    [*file, f"--ui-test-step=link-send:{code}"],
                    owner,
                )
            if joined.result() != owner_id:
                raise RuntimeError("the client joined another identity")
        if observer:
            for step in ("device-notice-ack", "device-notice-reopen"):
                contact_notice(case, observer, file, owner_id, step)
        slots = fresh / "profiles"
        if len(list(slots.iterdir())) != 1:
            raise RuntimeError("the wizard's slot outlived the link")
        case(
            "link-disconnect",
            [*file, "--ui-test-step=link-disconnect"],
            owner,
        )
        case(
            "link-wiped",
            [*file, "--ui-test-step=link-wiped"],
            fresh,
            peer=False,
        )
        if any(slots.iterdir()):
            raise RuntimeError("the wipe left the identity on disk")


def tray_driver(executable: str, script: str) -> list[str]:
    """Select the native driver; macOS requires a bundled executable."""
    root = Path(__file__).parent
    if sys.platform == "darwin":
        return [sys.executable, str(root / "macos-tray.py"), executable]
    if os.name == "nt":
        return [sys.executable, str(root / "windows-tray.py")]
    return ["/usr/bin/python3", str(root / script)]


def check_notice_click(root: Path, expected: str, completed: str) -> None:
    """Check the recipient and the Linux notification record."""
    if completed != expected:
        raise RuntimeError("notice restored the wrong recipient")
    if sys.platform == "linux":
        notice = json.loads((root / "notices.json").read_text())[-1]
        if not notice["summary"] or (
            notice["body"],
            notice["actions"][0],
        ) != ("&lt;b&gt;notice&lt;/b&gt; text", "default"):
            raise RuntimeError(f"unexpected notice: {notice}")


def display_diagnostics() -> "str":
    """Bounded, allowlisted state while xvfb-run still owns the server."""
    display = os.environ.get("DISPLAY", "")
    local = re.fullmatch(r":([0-9]{1,6})(?:\.[0-9]{1,3})?", display)
    number = local[1] if local else ""
    lines = [
        "Xvfb/display diagnostics (before xvfb-run cleanup):",
        f"DISPLAY={display if local and len(display) < 32 else 'unavailable'}",
        f"XAUTHORITY configured={bool(os.environ.get('XAUTHORITY'))}",
        "DBUS_SESSION_BUS_ADDRESS configured="
        f"{bool(os.environ.get('DBUS_SESSION_BUS_ADDRESS'))}",
    ]
    if local:
        lines.append(
            f"X11 socket exists={Path(f'/tmp/.X11-unix/X{number}').exists()}"
        )
    servers = 0
    for process in Path("/proc").glob("[0-9]*"):
        try:
            if (process / "comm").read_text().strip() != "Xvfb":
                continue
            fields = (process / "status").read_text().splitlines()
        except OSError:
            continue
        state = next((s for s in fields if s.startswith("State:")), "State: ?")
        lines.append(f"Xvfb pid={process.name} {state}")
        servers += 1
        if servers == 8:
            lines.append("Xvfb process listing capped at 8")
            break
    if not servers:
        lines.append("No live Xvfb process found in /proc")
    return "\n".join(lines)[:4096]


def _keyring_bus(*arguments: str) -> subprocess.CompletedProcess[str]:
    return subprocess.run(
        ["busctl", "--user", *arguments],
        capture_output=True,
        text=True,
        timeout=30,
        check=False,
    )


def _keyring_locked() -> bool | None:
    """Read the collection or confirm that its D-Bus service has no owner."""
    locked = _keyring_bus(
        "get-property",
        "org.freedesktop.secrets",
        "/org/freedesktop/secrets/aliases/default",
        "org.freedesktop.Secret.Collection",
        "Locked",
    )
    if locked.returncode != 0:
        owner = _keyring_bus(
            "call",
            "org.freedesktop.DBus",
            "/org/freedesktop/DBus",
            "org.freedesktop.DBus",
            "NameHasOwner",
            "s",
            "org.freedesktop.secrets",
        )
        if owner.returncode == 0 and owner.stdout.strip() == "b false":
            return None
    state = locked.stdout.strip()
    if locked.returncode != 0 or state not in ("b true", "b false"):
        detail = locked.stderr.strip()[-2048:]
        raise RuntimeError(
            f"Secret Service readiness probe failed: {detail or state}"
        )
    return state == "b true"


def unlock_keyring() -> None:
    """Restore the private CI provider and require an unlocked readback."""
    if os.environ.get("DYAPP_TEST_SECRET_SERVICE") != "1":
        return
    locked = _keyring_locked()
    if locked is False:
        return
    action = (
        "locked; replacing provider"
        if locked
        else "has no owner; starting provider"
    )
    print(f"Secret Service {action}", file=sys.stderr)
    replace = ["--replace"] if locked else []
    # The daemon it starts keeps any pipe open: no captured output.
    subprocess.run(
        [
            "gnome-keyring-daemon",
            *replace,
            "--unlock",
            "--components=secrets",
        ],
        input=b"dyapp-ci-test-keyring",
        stdout=subprocess.DEVNULL,
        stderr=subprocess.DEVNULL,
        timeout=30,
        check=True,
    )
    subprocess.run(
        [
            "gdbus",
            "wait",
            "--session",
            "--timeout",
            "25",
            "org.freedesktop.secrets",
        ],
        timeout=30,
        check=True,
    )
    if _keyring_locked() is not False:
        raise RuntimeError(
            "Secret Service recovery did not yield an unlocked collection"
        )


_TRANSITION = re.compile(
    r"^UI_SMOKE_TRANSITION:(sticker-import|sticker-reopen|sticker-peer-fetch|"
    r"flood-accept|flood-receive):(start|done|error)$",
    re.MULTILINE,
)


def last_transition(stdout: str) -> dc.Transition | None:
    """Keep the last complete marker from the fixed vocabulary."""
    latest = None
    for event in _TRANSITION.finditer(stdout):
        latest = event
    if latest is None:
        return None
    return {"operation": latest[1], "phase": latest[2]}


class CaseTimeout(RuntimeError):
    """Preserve the final structured event on a native subprocess timeout."""

    def __init__(self, message: str, stdout: str) -> None:
        super().__init__(message)
        self.transition = last_transition(stdout)


def run(
    arguments: Sequence[str | Path],
    timeout: int = 60,
    env: Mapping[str, str] | None = None,
) -> subprocess.CompletedProcess[str]:
    # Output goes to files, not pipes: WebKit helpers inherit it, and
    # sandboxed ones (bwrap --new-session) escape killpg, so waiting for
    # pipe EOF could hang forever.
    with (
        tempfile.TemporaryFile("w+") as out,
        tempfile.TemporaryFile("w+") as err,
    ):
        process = subprocess.Popen(
            arguments,
            stdout=out,
            stderr=err,
            env=env,
            start_new_session=os.name == "posix",
        )
        try:
            process.wait(timeout=timeout)
            timed_out = False
        except subprocess.TimeoutExpired:
            if os.name == "posix":
                os.killpg(process.pid, signal.SIGKILL)
            else:
                process.kill()
            process.wait()
            timed_out = True
        out.seek(0)
        err.seek(0)
        stdout, stderr = out.read(), err.read()
    if timed_out:
        raise CaseTimeout(
            f"UI suite timed out after {timeout}s: {arguments}\n"
            f"{stdout}\n{stderr}",
            stdout,
        )
    return subprocess.CompletedProcess(
        arguments, process.returncode, stdout, stderr
    )


def run_case(
    runner: Callable[..., subprocess.CompletedProcess[str]],
    unlock: Callable[[], None] | None,
    directory: Path,
    results: list[dc.CaseResult],
    result: dc.CaseResult,
    arguments: Sequence[str | Path],
    timeout: int,
    env: Mapping[str, str],
) -> subprocess.CompletedProcess[str]:
    started = time.monotonic()
    try:
        if unlock:
            unlock()
        process = runner(arguments, timeout=timeout, env=env)
        if (transition := last_transition(process.stdout)) is not None:
            result["last_transition"] = transition
        return process
    except CaseTimeout as error:
        if error.transition is not None:
            result["last_transition"] = error.transition
        raise
    finally:
        result["duration_ms"] = max(
            0, round((time.monotonic() - started) * 1000)
        )
        write_case_report(directory, results)


def read_varint(data: "bytes", offset: "int") -> tuple[int, int]:
    """Read a protobuf varint from a signed profile record."""
    value = 0
    for shift in range(0, 70, 7):
        if offset >= len(data):
            raise RuntimeError("truncated signed profile")
        byte = data[offset]
        offset += 1
        value |= (byte & 0x7F) << shift
        if byte < 0x80:
            return value, offset
    raise RuntimeError("invalid signed profile varint")


def signed_profile_payload(record_hex: "str") -> "bytes":
    """Extract the signed payload from identity.proto's bytes fields."""
    data = bytes.fromhex(record_hex)
    fields = {}
    offset = 0
    while offset < len(data):
        tag, offset = read_varint(data, offset)
        size, offset = read_varint(data, offset)
        if tag not in (10, 18, 26) or offset + size > len(data):
            raise RuntimeError("invalid signed profile fields")
        fields[tag >> 3] = data[offset : offset + size]
        offset += size
    if set(fields) != {1, 2, 3}:
        raise RuntimeError("incomplete signed profile")
    if len(fields[1]) != 32 or len(fields[3]) != 64:
        raise RuntimeError("incomplete signed profile")
    return fields[2]


def prepare_employer_fixture(
    case: dc.CaseRunner,
    file: Sequence[str],
    profile: str | Path,
    storage: Path,
) -> None:
    case(
        "profile-save-employer-fixture",
        [*file, "--ui-test-step=profile-save-employer-fixture"],
        profile,
    )
    # A resumed offline publication and its retry need the same company.
    # Seed protobuf field 29 in the closed store before either can sign it.
    slot = (storage / "active-profile").read_text().strip()
    database = storage / "profiles" / slot / "client.db"
    with contextlib.closing(sqlite3.connect(database)) as db, db:
        row = db.execute(
            "SELECT `value` FROM `settings` WHERE `key` = ?",
            ("profile_draft",),
        ).fetchone()
        if row is None:
            raise RuntimeError("Employer fixture requires a saved draft")
        company = b"Acme Corp"
        field = bytes((0xEA, 0x01, len(company))) + company
        db.execute(
            "UPDATE `settings` SET `value` = ? WHERE `key` = ?",
            (bytes(row[0]) + field, "profile_draft"),
        )


def _interrupt_profile_proof(executable: str, profile: Path) -> None:
    """Kill the application once it commits an unfinished proof cursor."""
    arguments = [
        executable,
        "--ui-test",
        "--ui-test-file",
        "--ui-test-step=profile-interrupt",
    ]
    env = dict(os.environ, DYAPP_TEST_CONFIG_DIR=str(profile))
    with subprocess.Popen(
        arguments,
        env=env,
        stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT,
        start_new_session=os.name == "posix",
    ) as process:
        assert process.stdout is not None
        try:
            _wait_profile_checkpoint(process.stdout.fileno())
        finally:
            if process.poll() is None:
                if os.name == "posix":
                    os.killpg(process.pid, signal.SIGKILL)
                else:
                    process.kill()
            process.wait(timeout=10)


def _wait_profile_checkpoint(fd: int) -> None:
    """Wait for the persisted cursor marker on a native subprocess pipe."""
    events: Queue[tuple[bool, bytes]] = Queue()
    reader = os.dup(fd)

    def read_checkpoint() -> None:
        output = b""
        with contextlib.suppress(OSError):
            try:
                while chunk := os.read(reader, 4096):
                    output = (output + chunk)[-8192:]
                    if b"UI_SMOKE_PROFILE_CURSOR" in output:
                        events.put((True, output))
                        return
            finally:
                os.close(reader)
        events.put((False, output))

    Thread(target=read_checkpoint, daemon=True).start()
    try:
        reached, output = events.get(timeout=30)
    except Empty as error:
        raise RuntimeError("profile proof checkpoint timed out") from error
    if not reached:
        raise RuntimeError(
            f"desktop exited before proof checkpoint: {output!r}"
        )


def profile_restart(
    case: dc.CaseRunner,
    executable: str,
    profile: Path,
    peer_id: str,
    node: Path,
    seed: str,
    env: Mapping[str, str],
) -> None:
    """Recover the reviewed draft and check that another launch is a no-op."""
    _interrupt_profile_proof(executable, profile)
    for name in ("profile-recover", "profile-recover-reopen"):
        if (
            case(
                name,
                ["--ui-test-file", "--ui-test-step=profile-recover"],
                profile,
            )
            != peer_id
        ):
            raise RuntimeError("profile recovery changed the identity")
        check_profile_readback(node, seed, peer_id, env, profile)


def check_profile_readback(
    node: Path,
    seed: str,
    peer_id: str,
    env: Mapping[str, str],
    storage: Path,
    hidden: bool = False,
) -> bytes:
    """Node's signed profile payload must equal the published local draft.

    Hidden, the node retains the ordinary record and the local draft advances.
    """
    slot = (storage / "active-profile").read_text().strip()
    database = storage / "profiles" / slot / "client.db"
    if not database.is_file():
        raise RuntimeError("published profile database missing locally")
    with contextlib.closing(sqlite3.connect(database)) as db:
        draft = db.execute(
            "SELECT `value` FROM `settings` WHERE `key` = ?",
            ("profile_draft",),
        ).fetchone()
        flag = db.execute(
            "SELECT `value` FROM `settings` WHERE `key` = ?",
            ("profile_hidden",),
        ).fetchone()
    if (flag is not None and flag[0] == b"\x01") != hidden:
        raise RuntimeError(f"profile hidden flag is {flag}, expected {hidden}")
    if draft is None:
        raise RuntimeError("published profile draft missing locally")
    readback = subprocess.run(
        [node, "get", seed, peer_id],
        env=env,
        capture_output=True,
        text=True,
        check=True,
        timeout=60,
    )
    result = json.loads(readback.stdout)
    if result.get("status") != "STATUS_OK" or not result.get("record"):
        raise RuntimeError(f"published profile readback failed: {result}")
    payload = signed_profile_payload(result["record"])
    if (payload == draft[0]) == hidden:
        raise RuntimeError(
            "node readback has wrong hidden or published version"
        )
    return payload


def forge_search_signature(node_storage: Path) -> None:
    """Flips the last byte, the signature, of the one record in the node's
    search index (profiles-idx.db or a later generation of it)."""
    indexes = sorted(node_storage.glob("profiles-idx*.db"))
    if len(indexes) != 1:
        raise RuntimeError(f"expected one search index, found {indexes}")
    with contextlib.closing(sqlite3.connect(indexes[0], timeout=30)) as db, db:
        rows = db.execute("SELECT `key`, `record` FROM `record`").fetchall()
        if len(rows) != 1:
            raise RuntimeError(f"expected one indexed record, got {len(rows)}")
        key, record = rows[0]
        forged = record[:-1] + bytes([record[-1] ^ 1])
        db.execute(
            "UPDATE `record` SET `record` = ? WHERE `key` = ?", (forged, key)
        )


def video_smoke(case: dc.CaseRunner, reports: Path) -> None:
    """Linux-only raw Tauri channel and Canvas smoke.

    Runs separately from account flows.
    """
    for size in ("360p", "720p"):
        with tempfile.TemporaryDirectory(dir=reports) as profile:
            case(
                f"video-{size}",
                [f"--ui-test-step=video:{size}"],
                profile,
                peer=False,
            )


def _file_sha256(path: Path) -> str:
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def _moderation_captures(output: Path, language: str) -> dict[str, str]:
    captures = {}
    for panel in ("blocked", "passed"):
        for width in (440, 1280):
            image = output / f"settings-{panel}-{language}-{width}.png"
            if image.stat().st_size == 0:
                raise RuntimeError(f"Empty native moderation capture: {image}")
            captures[image.name] = _file_sha256(image)
    return captures


def moderation_panels(
    case: dc.CaseRunner, reports: Path, executable: str
) -> None:
    """Run loaded-panel locale checks and retain Linux capture evidence."""
    output = Path(tempfile.mkdtemp(prefix="moderation-shots-", dir=reports))
    captures = {}
    for language in ("en", "ru"):
        flags = ["--ui-test-file", "--ui-test-step=settings-moderation"]
        if language == "ru":
            flags.append("--ui-test-ru")
        env = {"DYAPP_SMOKE_RU": "0"}
        if sys.platform.startswith("linux"):
            env["DYAPP_UI_SHOTS"] = str(output)
        with tempfile.TemporaryDirectory(dir=reports) as profile:
            case(f"moderation-{language}", flags, profile, extra_env=env)
        if sys.platform.startswith("linux"):
            captures.update(_moderation_captures(output, language))
    binary_sha256 = _file_sha256(Path(executable))
    (output / "receipt.json").write_text(
        json.dumps(
            {
                "executable_sha256": binary_sha256,
                "platform": sys.platform,
                "cases": ["moderation-en", "moderation-ru"],
                "captures": captures,
            },
            indent=2,
        )
    )


def readme_capture(
    case: dc.CaseRunner, reports: Path, executable: str, source: str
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
            captures[image.name] = _file_sha256(image)
    (output / "receipt.json").write_text(
        json.dumps(
            {
                "source_sha": source,
                "executable_sha256": _file_sha256(Path(executable)),
                "theme": "light",
                "font_percent": 100,
                "captures": captures,
            },
            indent=2,
        )
        + "\n"
    )


def client_panels(case: dc.CaseRunner, reports: Path, executable: str) -> None:
    source = os.environ.get("DYAPP_README_CAPTURE_SOURCE")
    if (
        source
        and sys.platform.startswith("linux")
        and os.environ.get("DYAPP_SMOKE_RU") != "1"
    ):
        readme_capture(case, reports, executable, source)
    moderation_panels(case, reports, executable)
    received_views(case, reports, executable)
    received_views(case, reports, executable, panel="link-review")
    received_views(case, reports, executable, panel="publication")


def received_views(
    case: dc.CaseRunner,
    reports: Path,
    executable: str,
    *,
    panel: str = "received-views",
) -> None:
    """Audit actual panes and retain source-bound Linux frames."""
    output = Path(tempfile.mkdtemp(prefix=f"{panel}-shots-", dir=reports))
    captures = {}
    cases = []
    states: tuple[str, ...] = (
        "loading",
        "populated",
        "empty",
        "initial-error",
        "retained-error",
        "no-query-match",
        "page-transition",
        "profile-return",
    )
    if panel == "link-review":
        states = ("choices", "photo-error", "preview", "saved")
    elif panel == "publication":
        states = ("pending",)
    elif panel != "received-views":
        raise ValueError("Unknown native capture panel")
    for language, theme, (scale, text) in product(
        ("en", "ru"), ("light", "dark"), (("100", "normal"), ("200", "large"))
    ):
        name = f"{panel}-{language}-{theme}-{text}"
        flags = [
            "--ui-test-file",
            f"--ui-test-step={panel}:{theme}:{scale}",
        ]
        if language == "ru":
            flags.append("--ui-test-ru")
        env = {"DYAPP_SMOKE_RU": "0"}
        if sys.platform.startswith("linux"):
            env["DYAPP_UI_SHOTS"] = str(output)
        with tempfile.TemporaryDirectory(dir=reports) as profile:
            case(name, flags, profile, timeout=300, extra_env=env)
        cases.append(name)
        if sys.platform.startswith("linux"):
            for state, width in product(states, (440, 1280)):
                image = output / (
                    f"{panel}-{state}-{theme}-{text}-{language}-{width}.png"
                )
                if image.stat().st_size == 0:
                    raise RuntimeError(f"Empty native view capture: {image}")
                captures[image.name] = _file_sha256(image)
    (output / "receipt.json").write_text(
        json.dumps(
            {
                "source_sha": os.environ.get("GITHUB_SHA"),
                "executable_sha256": _file_sha256(Path(executable)),
                "platform": sys.platform,
                "cases": cases,
                "captures": captures,
            },
            indent=2,
        )
    )


def write_case_report(
    directory: Path, results: Sequence[dc.CaseResult]
) -> None:
    report = directory / "desktop-ui-results.json"
    pending = report.with_suffix(".pending")
    pending.write_text(json.dumps(results, indent=2), encoding="utf-8")
    pending.replace(report)


def require_release_journeys(
    results: Sequence[dc.CaseResult], document: str | None = None
) -> None:
    if document is None:
        root = Path(__file__).resolve().parents[2]
        document = (root / "docs/testing/ui-testing.md").read_text(
            encoding="utf-8"
        )
    table = document.split("## Release journey test map\n\n", 1)[1]
    desktop = (
        row.rsplit("|", 2)[1]
        for row in table.split("\n\n", 1)[0].splitlines()[2:]
    )
    required = {
        step
        for cell in desktop
        for step in re.findall(r"`([a-z][a-z-]+)`", cell)
    }
    passed = {
        row["case"] for row in results if row["passed"] and row["exit"] == 0
    }
    missing = sorted(
        step
        for step in required
        if step not in passed and f"peers-{step}" not in passed
    )
    if missing:
        raise RuntimeError(
            f"Missing passed desktop release journeys: {', '.join(missing)}"
        )


def search_without_provider(
    case: dc.CaseRunner, node: Path, profile: str
) -> None:
    """Exercise real search with an answering store-only node."""
    storage = Path(profile)
    with socket.socket() as probe:
        probe.bind(("127.0.0.1", 0))
        seed = f"127.0.0.1:{probe.getsockname()[1]}"
    env = dict(
        os.environ,
        DYAPPD_LISTEN=json.dumps([seed]),
        DYAPPD_EXTERNAL=json.dumps([seed]),
        DYAPPD_STORAGE_DIR=str(storage / "store-only-node"),
        DYAPPD_ROLES='["store"]',
        DYAPPD_NETWORK_ID_POW_BITS="8",
    )
    subprocess.run(
        [node, "keygen"],
        env=env,
        check=True,
        stdout=subprocess.DEVNULL,
        timeout=600,
    )
    server = start_smoke_node(node, env, seed, storage / "store-only-node.log")
    try:
        flags = ["--ui-test-file"]
        peer = case(
            "store-only-connect",
            [*flags, f"--ui-test-step=wizard-connect:{seed}"],
            profile,
        )
        reopened = case(
            "search-store-only",
            [*flags, "--ui-test-step=search-store-only"],
            profile,
        )
        if reopened != peer:
            raise RuntimeError("store-only search changed the active identity")
    finally:
        server.terminate()
        server.wait(timeout=30)


def smoke_node(executable: Path) -> Path | None:
    configured = os.environ.get("DYAPP_SMOKE_NODE")
    if configured is not None:
        node = Path(configured)
        if not node.is_file():
            raise RuntimeError(
                f"Configured desktop smoke node is missing: {node}"
            )
        return node.resolve()
    name = "dyappd.exe" if sys.platform == "win32" else "dyappd"
    node = executable.with_name(name)
    return node.resolve() if node.is_file() else None


def start_smoke_node(
    node: Path, env: Mapping[str, str], seed: str, log: Path
) -> subprocess.Popen[bytes]:
    started = subprocess.Popen(
        [node],
        env=env,
        stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT,
    )
    pipe = started.stdout
    assert pipe is not None
    host, port = seed.split(":")
    address = f"listening address=/ip4/{host}/tcp/{port}".encode()
    ready: Queue[bool] = Queue()

    def record_output() -> None:
        listening = False
        with pipe, log.open("ab") as out:
            for line in pipe:
                out.write(line)
                out.flush()
                plain = re.sub(rb"\x1b\[[0-9;]*m", b"", line).rstrip()
                if not listening and plain.endswith(address):
                    listening = True
                    ready.put(True)
        if not listening:
            ready.put(False)

    output = Thread(target=record_output, daemon=True)
    output.start()
    try:
        if ready.get(timeout=60):
            return started
        reason = "exited before its TCP listener was ready"
    except Empty:
        reason = "timed out waiting for its TCP listener"
    if started.poll() is None:
        started.kill()
    started.wait(timeout=10)
    output.join(timeout=10)
    details = log.read_text(errors="replace")[-4096:] if log.exists() else ""
    raise RuntimeError(f"dyappd {reason}:\n{details}")
