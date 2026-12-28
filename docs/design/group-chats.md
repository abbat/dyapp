# Group chats

The agreed group chat model supports up to 1000 members. One MLS ciphertext goes to the
current epoch topic instead of a copy per member; Commit and Welcome still use personal
mailboxes. Groups do not have read receipts. MLS, bootstrap delivery and client presentation
are planned stages, not implemented behavior.

## Current local storage API

`rust/client/src/store/groups` creates the reserved schema and exposes typed local records:
`Group`, `GroupMember`, `GroupLink`, `GroupCursor`, `GroupMention` and `GroupEvent`.
`Store` provides checked reads and upserts for those records, plus `set_group_flag` and
`append_group_event`.

- Group properties and member role/state/source change only at the same or a newer epoch.
  An older epoch cannot replace current data.
- `muted` and `favorite`, and member cards, use last-writer-wins authority by HLC and device.
  Card operation is the tie-breaker inside an epoch. Equal or older authority cannot replace
  newer data.
- Invite links have sealed secrets and epoch-scoped revocation. A cursor advances only when
  `(epoch, seq)` does not go backwards. Mention unread state is explicit. System events use
  monotonically assigned `event_order` and are read by `(after_arrival, event_order)`.
- IDs, text lengths, blobs, enum values and timestamp ranges are validated before writes.
  Runtime values are SQL parameters; in-code table/column identifiers are constant. Existing
  1:1 tables and behavior are unchanged, and no migration is added.

The focused API tests cover a round trip, epoch/card/flag conflicts, link revocation,
monotonic cursors, mention read state, event ordering, 1000 members and invalid input.
`make quality` runs them with the other client tests. Later stages must use this API rather
than issuing ad hoc SQL against group tables.

## Deferred stages

Per-group MLS epochs and FFI, bootstrap topic delivery/replication, invite admission,
membership operations and Desktop/Android/iOS presentation are separate dependent tasks.
The invite design must name the join-request recipient, approval owner and secret handoff
before membership implementation begins.
