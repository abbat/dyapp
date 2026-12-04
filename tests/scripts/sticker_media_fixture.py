"""Expire uploaded sticker media on a suite-owned local node."""

import contextlib
import sqlite3
from pathlib import Path


def expire_sticker_media(node_storage: Path, owner: str) -> None:
    """Advance only this isolated sender's attachment deadlines, not clocks.

    Quarantine generated blob files to model completed expiry without waiting
    for node maintenance. Signed packets and MLS history stay intact; the
    receiver has no saved pack or retained image yet. Nothing is deleted.
    """
    if len(owner) != 64 or any(char not in "0123456789abcdef" for char in owner):
        raise ValueError("invalid sticker sender Peer ID")
    database = node_storage / "media.db"
    if not database.is_file():
        raise RuntimeError("sticker media database is missing")
    with contextlib.closing(sqlite3.connect(database, timeout=30)) as db, db:
        blobs = db.execute(
            "SELECT DISTINCT `blobs`.`hash` FROM `blobs` "
            "JOIN `attachments` ON `blobs`.`owner` = `attachments`.`slot` "
            "WHERE `attachments`.`owner` = ?",
            (owner,),
        ).fetchall()
        changed = db.execute(
            "UPDATE `attachments` SET `expires` = ? WHERE `owner` = ?",
            (0, owner),
        ).rowcount
    if changed < 1 or not blobs:
        raise RuntimeError("no sticker attachment deadline was advanced")
    quarantine = node_storage / "expired-sticker-media" / owner
    quarantine.mkdir(parents=True, exist_ok=True)
    moved = 0
    for (digest,) in blobs:
        if len(digest) != 32:
            raise RuntimeError("invalid isolated media hash")
        name = digest.hex()
        source = node_storage / "data" / name[:2] / name[2:4] / name
        if source.is_file():
            source.replace(quarantine / name)
            moved += 1
    if not moved:
        raise RuntimeError("no individual sticker blob was quarantined")
