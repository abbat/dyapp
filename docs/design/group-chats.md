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
- IDs, text lengths, blobs, enum values and timestamp ranges are validated before writes. No
  permission bits are defined yet, so a nonzero mask is refused. At most
  `MAX_GROUP_MEMBERS` (1000) invited, current or pending members are admitted atomically; updates
  for an existing current member and inactive history do not consume another slot.
  Runtime values are SQL parameters; in-code table/column identifiers are constant. Existing
  1:1 tables and behavior are unchanged, and no migration is added.

The focused API tests cover a round trip, epoch/card/flag conflicts, link revocation,
monotonic cursors, mention read state, event ordering, 1000 members and invalid input.
`make quality` runs them with the other client tests. Later stages must use this API rather
than issuing ad hoc SQL against group tables.

## Current MLS and FFI API

The existing `dyapp_messaging::mls::Device` stores OpenMLS state by group ID. `Group` and the
UniFFI `MlsGroup` expose the current `epoch` and `epoch_topic`. The topic is 32 bytes exported
with the versioned label `dyapp/group-topic/v1`, with the group ID as exporter context. Every
member derives the same topic at the same epoch; a Commit changes only that group's topic.
OpenMLS rejects application messages from another group or an already-replaced epoch.

Creation and joining return a `Welcome`; member changes return a `Commit`. These are separate
values so later delivery stages can keep them in personal device mailboxes. Topic bytes are
bearer routing capabilities, not plaintext; they must stay out of logs and untrusted UI. The FFI
exposes no secret-bearing `Debug` output.

## Deferred stages

Bootstrap topic delivery/replication, invite admission, membership operations and
Desktop/Android/iOS presentation are separate dependent tasks.
The invite design must name the join-request recipient, approval owner and secret handoff
before membership implementation begins.
