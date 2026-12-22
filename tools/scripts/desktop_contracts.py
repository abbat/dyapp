"""Concrete native smoke helper and case-runner interfaces."""

from collections.abc import Callable, Mapping, Sequence
from pathlib import Path
import subprocess
from typing import NotRequired, Protocol, TypedDict


class Transition(TypedDict):
    operation: str
    phase: str


class CaseResult(TypedDict):
    case: str
    exit: int | None
    passed: bool
    duration_ms: NotRequired[int]
    metrics: NotRequired[object]
    last_transition: NotRequired[Transition]


class Notice(TypedDict):
    replaces: int
    summary: str
    body: str
    actions: list[str]


class CaseRunner(Protocol):
    def __call__(
        self,
        name: str,
        extra: Sequence[str],
        profile: str | Path,
        broken: bool = False,
        peer: bool = True,
        timeout: int = 120,
        launcher: Sequence[str] = (),
        extra_env: Mapping[str, str] | None = None,
    ) -> str | None:
        """Run one smoke case and return its optional peer marker."""


class NativeSmoke(Protocol):
    def run_case(
        self,
        runner: Callable[..., subprocess.CompletedProcess[str]],
        unlock: Callable[[], None] | None,
        directory: Path,
        results: list[CaseResult],
        result: CaseResult,
        arguments: Sequence[str | Path],
        timeout: int,
        env: Mapping[str, str],
    ) -> subprocess.CompletedProcess[str]:
        """Run and time one case, preserving its report on failure."""

    def media_cache(
        self,
        case: CaseRunner,
        profile: Path,
        flags: Sequence[str],
        peer_id: str,
        contact: str,
    ) -> None:
        """Verify cache settings and confirmed clearing across restarts."""

    def sticker_packs(
        self,
        case: CaseRunner,
        profile: str | Path,
        mode: str,
        flags: Sequence[str],
        peer_id: str,
    ) -> None:
        """Verify persistent sticker imports for the selected storage mode."""

    def russian_sticker_packs(self, case: CaseRunner, reports: Path) -> None:
        """Exercise the localized Windows sticker collection."""

    def forward_exchange(
        self,
        case: CaseRunner,
        reports: Path,
        seed: str,
        source: tuple[str | Path, str],
        forwarder: tuple[str | Path, str],
        file: Sequence[str],
    ) -> tuple[Path, str]:
        """Verify forwarding and return the isolated destination slot."""

    def isolated_peer_launcher(self) -> Sequence[str]:
        """Use a separate session bus on Linux."""

    def sticker_exchange(
        self,
        case: CaseRunner,
        sender: tuple[str | Path, str],
        recipient: tuple[str | Path, str],
        file: Sequence[str],
    ) -> None:
        """Await both clients through the saved-pack reply."""

    def linked(
        self,
        case: CaseRunner,
        reports: Path,
        target: tuple[str | Path, str],
        seed: str,
        file: Sequence[str],
        observer: tuple[str | Path, str] | None = None,
    ) -> None:
        """Link and revoke a device and optionally check the notice."""

    def tray_driver(self, executable: str, script: str) -> list[str]:
        """Select the platform tray automation command."""

    def check_notice_click(
        self, root: Path, expected: str, completed: str
    ) -> None:
        """Check the recipient and the Linux notification record."""

    def display_diagnostics(self) -> str:
        """Describe bounded display state."""

    def unlock_keyring(self) -> None:
        """Unlock the isolated provider when needed."""

    def run(
        self,
        arguments: Sequence[str | Path],
        timeout: int = 60,
        env: Mapping[str, str] | None = None,
    ) -> subprocess.CompletedProcess[str]:
        """Run a bounded text subprocess."""

    def read_varint(self, data: bytes, offset: int) -> tuple[int, int]:
        """Parse a bounded signed-profile field."""

    def signed_profile_payload(self, record_hex: str) -> bytes:
        """Extract the signed payload."""

    def prepare_employer_fixture(
        self,
        case: CaseRunner,
        file: Sequence[str],
        profile: str | Path,
        storage: Path,
    ) -> None:
        """Save the draft and seed its company before publication."""

    def profile_restart(
        self,
        case: CaseRunner,
        executable: str,
        profile: Path,
        peer_id: str,
        node: Path,
        seed: str,
        env: Mapping[str, str],
    ) -> None:
        """Recover a reviewed publication after terminating its process."""

    def check_profile_readback(
        self,
        node: Path,
        seed: str,
        peer_id: str,
        env: Mapping[str, str],
        storage: Path,
        hidden: bool = False,
    ) -> bytes:
        """Check local and published profile versions."""

    def forge_search_signature(self, node_storage: Path) -> None:
        """Corrupt one isolated fixture record."""

    def expire_sticker_media(self, node_storage: Path, owner: str) -> None:
        """Quarantine isolated expired media."""

    def video_smoke(self, case: CaseRunner, reports: Path) -> None:
        """Run both raw video smoke sizes."""

    def client_panels(
        self, case: CaseRunner, reports: Path, executable: str
    ) -> None:
        """Run focused native presentation audits and capture inventories."""

    def moderation_panels(
        self, case: CaseRunner, reports: Path, executable: str
    ) -> None:
        """Run loaded moderation panels in both locales."""

    def received_views(
        self, case: CaseRunner, reports: Path, executable: str
    ) -> None:
        """Audit received views and retain source-bound native frames."""

    def write_case_report(
        self, directory: Path, results: Sequence[CaseResult]
    ) -> None:
        """Replace the case report with a complete snapshot."""

    def require_release_journeys(self, results: Sequence[CaseResult]) -> None:
        """Require passing results for the desktop release journey map."""

    def search_without_provider(
        self, case: CaseRunner, node: Path, profile: str
    ) -> None:
        """Check search against a store-only fixture."""

    def smoke_node(self, executable: Path) -> Path | None:
        """Resolve the required or adjacent smoke node."""

    def start_smoke_node(
        self, node: Path, env: Mapping[str, str], seed: str, log: Path
    ) -> subprocess.Popen[bytes]:
        """Start one isolated native smoke node."""
