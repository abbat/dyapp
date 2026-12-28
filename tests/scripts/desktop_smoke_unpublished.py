from __future__ import annotations

from collections.abc import Sequence
from pathlib import Path
import tempfile
from typing import TYPE_CHECKING

if TYPE_CHECKING:
    import desktop_contracts as dc


def chat_exchange(
    case: dc.CaseRunner,
    reports: Path,
    seed: str,
    file: Sequence[str],
) -> None:
    owner = Path(tempfile.mkdtemp(prefix="unpublished-owner-", dir=reports))
    peer = Path(tempfile.mkdtemp(prefix="unpublished-peer-", dir=reports))
    owner_id = case("unpublished-owner-create", file, owner)
    peer_id = case("unpublished-peer-create", file, peer)
    if owner_id == peer_id:
        raise RuntimeError(
            "unpublished chat clients generated the same Peer ID"
        )
    for root, identity in ((owner, owner_id), (peer, peer_id)):
        connected = case(
            "unpublished-connect",
            [*file, f"--ui-test-step=connect:{seed}"],
            root,
        )
        if connected != identity:
            raise RuntimeError(
                "unpublished chat connection replaced an identity"
            )
    published = case(
        "unpublished-peer-publish",
        [*file, "--ui-test-step=profile-publish-photo"],
        peer,
        timeout=180,
    )
    if published != peer_id:
        raise RuntimeError("unpublished chat peer changed its identity")
    case(
        "unpublished-first",
        [*file, f"--ui-test-step=peer:chat-unpublished:{peer_id}"],
        owner,
        timeout=180,
    )
    case(
        "unpublished-reply",
        [*file, f"--ui-test-step=peer:chat-reply:{owner_id}"],
        peer,
        timeout=180,
    )
