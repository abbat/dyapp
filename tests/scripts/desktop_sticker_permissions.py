"""Read sticker permissions from disposable native Desktop slots."""

from __future__ import annotations

from collections.abc import Sequence
import contextlib
from pathlib import Path
import sqlite3
from typing import TYPE_CHECKING

if TYPE_CHECKING:
    from desktop_contracts import CaseRunner


def _sticker_database(root: str | Path) -> sqlite3.Connection:
    storage = Path(root)
    slot = (storage / "active-profile").read_text().strip()
    database = storage / "profiles" / slot / "client.db"
    return sqlite3.connect(database.resolve().as_uri() + "?mode=ro", uri=True)


def _shared_sticker_packs(root: str | Path, contact: str) -> set[bytes]:
    with contextlib.closing(_sticker_database(root)) as db:
        return {
            bytes(row[0])
            for row in db.execute(
                "SELECT `pack_id` FROM `sticker_shared_packs`"
                " WHERE `peer_id` = ?",
                (contact,),
            )
        }


def cancel_sticker_permission(
    case: CaseRunner,
    file: Sequence[str],
    owner: str | Path,
    contact: str,
) -> None:
    packs = _shared_sticker_packs(owner, contact)
    if len(packs) != 1:
        raise RuntimeError(
            "The ordinary sticker send must create one sharing permission"
        )
    case(
        "peers-sticker-permission-cancel",
        [*file, f"--ui-test-step=peer:sticker-permission-cancel:{contact}"],
        owner,
        timeout=120,
    )
    if _shared_sticker_packs(owner, contact) != packs:
        raise RuntimeError("Cancel changed the exact sharing permission")


def _delivered_sticker_writes(root: str | Path) -> set[tuple[bytes, bytes]]:
    with contextlib.closing(_sticker_database(root)) as db:
        return {
            (bytes(mailbox), bytes(envelope))
            for mailbox, envelope in db.execute(
                "SELECT `mailbox`, `envelope_id` FROM `outbox`"
                " WHERE `awaits_receipt` = 1 AND `accepted_at_ms` IS NOT NULL"
                " AND `chat_group` IS NOT NULL AND `chat_message_id` IS NULL"
            )
        }


def confirm_sticker_permission(
    case: CaseRunner,
    file: Sequence[str],
    owner: tuple[str | Path, str],
    kept: str,
    forgotten: tuple[Path, str] | None,
) -> None:
    if forgotten is None:
        raise RuntimeError("The sticker fixture needs the third contact")
    storage, owner_id = owner
    contact_root, contact_id = forgotten

    def step(action: str, root: str | Path, contact: str) -> None:
        case(
            f"peers-sticker-permission-{action}",
            [
                *file,
                f"--ui-test-step=peer:sticker-permission-{action}:{contact}",
            ],
            root,
            timeout=120,
        )

    step("share", storage, contact_id)
    packs = _shared_sticker_packs(storage, kept)
    if len(packs) != 1 or _shared_sticker_packs(storage, contact_id) != packs:
        raise RuntimeError(
            "Both test contacts must have permission for the same pack"
        )
    (pack,) = packs
    step("confirm", storage, contact_id)
    if (
        _shared_sticker_packs(storage, contact_id)
        or _shared_sticker_packs(storage, kept) != packs
    ):
        raise RuntimeError(
            "Confirmation did not revoke only the selected contact"
        )
    before = _delivered_sticker_writes(contact_root)
    step("request", contact_root, owner_id)
    writes = _delivered_sticker_writes(contact_root) - before
    if len(writes) != 1:
        raise RuntimeError(
            "The second contact must deliver one late request to the node"
        )
    (write,) = writes
    step("receive", storage, contact_id)
    with contextlib.closing(_sticker_database(storage)) as db:
        applied = db.execute(
            "SELECT `kind` FROM `inbox`"
            " WHERE `mailbox` = ? AND `envelope_id` = ?",
            write,
        ).fetchone()
        response = db.execute(
            "SELECT 1 FROM `sticker_pack_responses`"
            " WHERE `peer_id` = ? AND `pack_id` = ?",
            (contact_id, pack),
        ).fetchone()
    # StateChange records the authenticated request even after revocation.
    if applied != (2,) or response is not None:
        raise RuntimeError("Expected the exact late request with no response")
