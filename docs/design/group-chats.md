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
- IDs, text lengths, blobs, enum values and timestamp ranges are validated before writes. Unknown
  permission bits are refused; the approved role matrix defines the mask. At most
  `MAX_GROUP_MEMBERS` (1000) invited, current or pending members are admitted atomically; updates
  for an existing current member and inactive history do not consume another slot.
  Runtime values are SQL parameters; in-code table/column identifiers are constant. Existing
  1:1 tables and behavior are unchanged, and no migration is added.

The focused API tests cover a round trip, epoch/card/flag conflicts, link revocation,
monotonic cursors, mention read state, event ordering, 1000 members and invalid input.
`make quality` runs them with the other client tests. Later stages must use this API rather
than issuing ad hoc SQL against group tables.

## Current Session API

`Session::create_group` creates the MLS group, applies its first metadata Commit and atomically
persists the local projection, creation event, sealed device state and personal-mailbox writes.
It returns the group ID and prepared Welcome/Commit envelopes for delivery. Multiple devices
of one identity share one metadata member, so additional owner devices cannot create duplicate
Peer IDs or an extra owner. `Session::join_group`
processes a Welcome followed by its metadata Commit, then persists the same epoch-two projection.
A failed create or join invalidates the in-memory MLS device so partially advanced state cannot be
reused. Local member cards and group flags survive later metadata projections; creation events
are deduplicated by their group, epoch, kind, actor and target.

`Session::add_group_member` lets a current owner or admin add one identity's devices. It emits the
membership Commit to existing devices, a Welcome to the new devices and the following metadata
Commit to every device, then atomically stores the epoch projection, member-added event and writes.
The new identity joins from that Welcome and metadata Commit. Existing members call
`Session::apply_group_commit`: a membership Commit persists only sealed MLS state while its older
metadata is expected, and the following metadata Commit atomically updates projection and the
member-added event. `Session::remove_group_member` lets an owner/admin remove another ordinary
member, refuses self/owner removal, and records `Removed` history rather than deleting the member
row. Remaining devices receive both Commits; existing members record add/remove events with the
verified Commit sender as actor. `Session::ban_group_member` is owner-only and records `Banned`
history; MLS removal blocks reading and writing, and KeyPackage owner validation blocks readmission
before another Add. `Session::set_group_member_role` is owner-only and changes a current member
between Admin and Member in one metadata Commit, advances that member's `since_epoch` to the
Commit epoch and preserves member cards. The epoch advance lets the epoch-aware upsert accept the
new role instead of retaining the old permissions.
Role changes do not fabricate add/remove/ban lifecycle events. Link admission and group application
messages are subsequent stages. The Session API does not yet send the returned envelopes through
bootstrap.

## Current system feed API

`ChatSession.groups`, `group` and `group_members` expose typed group/member projections with the
same roles, states, sources, epochs and cards as the Store. The group list is bounded and ordered by
name/ID. `create_group`, `join_group` and `apply_group_commit` use the same Session and signed
profile records. Opaque `GroupWrite` values expose only mailbox/ID, never signed bytes or write
tokens. `add_group_member`, `remove_group_member`, `ban_group_member` and
`set_group_member_role` use the same boundary.

`Session::mark_group_reactions_read(group_id)` clears only the selected standalone group's local
reaction unread flags. It validates the group, persists the transition without outbound writes and
leaves pair read receipts and mention state unchanged. Desktop invokes the same Store transition
after presenting the visible current group. Android and iOS invoke it through `GroupFeed` only for
the current successful snapshot; failed or stale snapshots do not clear unread state.

The FFI `GroupFeed` projects events in `(after_arrival, event_order)` order with Created,
MemberAdded, MemberRemoved and MemberBanned kinds; unknown kinds become `Neutral(kind)`. Mentions
retain author/message order and explicit unread state. `set_mention_unread` updates one row, and
`clear` deletes only the selected group's events and mentions without touching membership or other
groups. Native clients share this read/update API instead of projecting event kinds independently.
Desktop group history also projects the current reaction aggregates for each exact message key.
Its message rows reuse the shared reaction picker and authenticated submission; completion refreshes
the same group with its own generation/current-group guards instead of opening a pair chat.
Android `GroupFeed.messages` uses the same exact reaction projection, and group message rows reuse
the native long-press picker, aggregates and authenticated submission for live texts.

## Current MLS and FFI API

The existing `dyapp_messaging::mls::Device` stores OpenMLS state by group ID. `Group` and the
UniFFI `MlsGroup` expose the current `epoch` and `epoch_topic`. The topic is 32 bytes exported
with the versioned label `dyapp/group-topic/v1`, with the group ID as exporter context. Every
member derives the same topic at the same epoch; a Commit changes only that group's topic.
OpenMLS rejects application messages from another group or an already-replaced epoch.

`Session::submit_group_writes` delivers one already-staged operation through the shared durable
outbox. A delivery failure keeps the caller's group ID and retries exact prepared bytes after
restart without drafting another Commit. Valid invite join requests are verified and persisted at
the receive boundary; duplicate intake is idempotent, and successful approval removes pending state
in the same metadata transaction while accepted-request dedupe prevents a second addition. Desktop
encodes invites as versioned `dyapp/group-invite/v1` URLs with hexadecimal group, link and secret
fields plus creator, epoch, optional expiry/use limit and approval. These URLs are user-facing join
capabilities, distinct from signed mailbox envelopes and WriteTokens.

Creation and joining return a `Welcome`; `MlsGroup.add` returns typed `MlsAdd { commit, welcome }`
for current and new device mailboxes. Member removal returns a Commit. Topic bytes are
bearer routing capabilities, not plaintext; they must stay out of logs and untrusted UI. The FFI
exposes no secret-bearing `Debug` output.

## MLS group metadata

`GroupMetadata` and `GroupMemberMetadata` carry group properties, role/state/source and epoch in a
bounded 256 KiB unknown `GroupContextExtensions` payload (`0x4459`). Creation and membership
operations produce their ordinary Commit/Welcome first and a metadata Commit on the next epoch.
The group requires `0x4459` in Required Capabilities and every device KeyPackage plus the creator's
leaf configuration declares support for it, so OpenMLS accepts both the initial context and invited members. Receivers process Welcome
and Commit in that order. Non-metadata extensions must remain unchanged;
group/epoch binding, role/state/source, owner/member limits, IDs and permissions are validated
before merge. `Group::metadata` reads the current projection and `Group::set_metadata` creates the
next epoch's Commit. Local flags and member cards remain separate from this shared projection.
On receipt, Add/Remove and metadata Commits require a current owner/admin sender. Ordinary member
changes are refused before merge, and role or ban-state changes additionally require the owner.
Groups without the metadata extension retain the one-to-one device lifecycle behavior.

### Why

Creation with invited devices has a membership Commit at epoch 1 and a metadata Commit at epoch 2;
creation without invited devices starts with the metadata Commit at epoch 1. The metadata producer
uses the next MLS epoch instead of a hard-coded value. Keeping the old fixed epoch 1 would reject
creation with an initial member before any projection could be persisted. Role changes alter
permissions rather than membership, so they use one metadata Commit and leave the existing lifecycle
event sequence intact; introducing an add/remove/ban event for them would misstate the transition.
Role changes also advance the member's `since_epoch`: leaving it unchanged makes the epoch-aware
member upsert discard the new role and retain the old permissions.

## Bootstrap group topic delivery

The maintainer approved capability-based group fetch on 2026-12-29. `/dyapp/mailbox` now accepts
`group_fetch(topic, after_seq, limit)` and returns `next_seq` with the envelopes. The 32-byte epoch
topic is the bearer read capability; the read has no device signature, challenge, server-side cursor
or ACK. Existing sender-signed `put` and envelope replication are reused, so one MLS ciphertext is
stored once per `(topic, message ID)` and expires under the normal TTL.

A node returns message-class rows in increasing local `seq`, including only unexpired rows. A client
persists `(group, topic, node, epoch, seq)` and rejects stalled progress. `NOT_FOUND` for a nonzero
cursor with no unexpired rows marks that cursor expired; an empty initial topic remains `OK`.
Messages are never deleted by group reads. Cross-node merges drop duplicate 16-byte message IDs in
first-seen order, and wrong-topic/malformed responses fail closed. Older nodes answer `UNSUPPORTED`
for the new oneof; existing personal mailbox requests and cursors are unchanged.

## Approved role matrix (planned)

The maintainer approved the owner/admin/member matrix on 2026-12-29. Owners can perform every
operation, including role changes and bans. Admins can add/remove members, manage invite links,
edit group info and pin messages. Members can publish only their own member card and messages.
A ban blocks reading, writing and readmission until a separate unban Commit.

## Current invite link and request API

`Session::create_group_invite` lets an owner/admin create a bounded link with a random 16-byte ID
and 32-byte capability secret. Storage seals the secret with `(group_id, link_id)` AAD; the raw
secret is returned only for sharing. `Session::revoke_group_invite` revokes it at the current epoch.
`GroupInvite::join_request` binds requester identity and device, and `verify_group_join_request`
checks the device certificate, HMAC-SHA256, group/link/epoch, expiry, use limit and requester ban
state. Wrong devices, proofs and link states fail closed. `approve_group_join_request` additionally
requires a current link creator and owner/admin approver, writes `JoinedThroughLink`/`via_link`, and
inserts `(requester, request_id)` atomically with the metadata Commit and outbox. A replay cannot
create a second Commit. Pending requests survive restart with the same 16-byte OpenMLS group ID
used by the group projection. `prepare_group_join_request` writes a length-prefixed, domain-separated
request to every creator device mailbox through the existing durable path; `send_staged` sends it
without a second wrapper. The requester joins from the returned Welcome and metadata Commit.

## Approved invite admission contract (planned)

The maintainer approved inviter-mediated admission on 2026-12-29. A link names its group, 16-byte
link ID, creator Peer ID, a 32-byte random capability secret, creation epoch, optional expiry/use
limit and whether approval is required. The locally stored secret remains sealed with
`(group_id, link_id)` AAD. It is never a group or MLS epoch secret.

The joiner sends a request to the link creator's personal device mailboxes through the existing
verified E2E path. The signed request contains a random request ID, requester identity/device,
group/link IDs and the link's creation epoch. An HMAC-SHA256 over the domain-separated canonical
request, keyed by the link secret, proves possession without putting the raw secret in the request.
The creator must be a current member. If the creator lacks admission permission or the link requires
approval, the request is forwarded through the same personal-mailbox protection to a current owner
or admin. Bootstrap stores no join request, capability or approval queue.

Before any Commit, the approving owner/admin checks at the current epoch: their role/permission,
requester device binding, group/link IDs, revocation, expiry, maximum uses and the target's ban
state. A replay of `(requester, request_id)` is deduplicated and cannot create another Commit.
Wrong groups, devices, stale roles and stale epochs fail closed. Removed identities may return only
through a new valid admission; banned identities cannot until a Commit lifts the ban. Concurrent
admin Commits use the ordinary epoch gap/retry path, never last-writer-wins membership.

Only after the membership Commit does the approver send the MLS Welcome to the requester's verified
device KeyPackage mailbox. No capability, request contents, Welcome or member secret enters a group
topic, bootstrap metadata, logs or untrusted UI. An offline creator/admin delays admission and the
requester retries through the normal durable path.

Revoking a compromised link blocks later admissions but does not silently remove members already
admitted; removal or ban requires its own Commit. Link uses are counted from member rows carrying
`via_link`, so the counter cannot drift from membership state.

### Why

Participant-mediated admission keeps authoritative membership, bans and role checks with the group
members instead of a node that cannot validate them. Its cost is online-participant discovery and
personal-mailbox forwarding. Bootstrap-mediated admission was rejected because it would expose the
capability and membership metadata without providing authoritative group state.

## Deferred stages

Android/iOS membership, invite operations and presentation remain separate dependent tasks. Desktop
uses the typed membership and invite UI described in [Desktop screens](desktop-screens.md#chats).
These stages do not yet publish group messages.
