# Client local storage design

The Rust client keeps active MLS handles in memory and seals them to SQLite. This design gives each
local identity durable chats, preferences and pending delivery while preserving the existing
[per-identity desktop slot](../development/desktop-identity-storage.md#multiple-identity-layout).
The Linux desktop
uses the Store for profile drafts, privacy settings, likes, durable text/photo/sticker histories,
pending delivery and mailbox work. The identity-bound version-1 schema is shared with the core.
Before the first release, schema changes edit version 1 in place, without migration. It persists
the per-profile view-sending choice, local pass history, group ID catalog and like/unlike ledger.
The store can atomically stage a sealed MLS snapshot and exact signed outbox records,
reopen due records and schedule retries. It also commits an own interaction event, its HLC,
like/view state, sealed MLS snapshot and exact outbox writes in one transaction before network
delivery.
Inbox dedupe and pending ACKs are now atomic with a sealed MLS snapshot, and
`Session::receive` uses them for one-to-one chat and sends delivery receipts. The Linux desktop
calls it while polling the active identity's mailbox and exposes the resulting local projection
through its Chats list and thread controls.

## Why each identity has a SQLite database

One transaction commits the sealed MLS state with inbox or outbox work before sending or
acknowledging over the network. A restart can then retry the exact ciphertext and deduplicate
received envelopes. JSON files would require a custom journal to provide that guarantee. Bundled
SQLite adds native code to client packages and gives each identity one database to back up.

The platform key backend holds the identity and MLS sealing keys. Local history and preferences
rely on platform data protection or desktop disk encryption. Whole-database encryption would add
key recovery and migration work, and can be revisited if the local threat model changes.

## Ownership and location

Before the first app release, stored client databases have no compatibility promise. Change the
version-1 schema directly and remove obsolete database migration paths; do not spend work on
migrating development databases. Recreate a development database or restore a matching backup.
Keep fail-closed checks for missing secrets, wrong identity and unknown schema versions.
The ADR trigger checker also matches `CREATE TABLE` in test fixtures. Such commits need the
storage ADR trailer even when the production schema does not change.

Public Store helpers own their transactions. Within an existing write transaction, use the
internal in-transaction helpers so the caller can commit or roll back the entire operation.

The app supplies an absolute database path to the Rust store; the store never guesses an OS
directory or creates an identity key. On desktop, a new identity's database belongs under
`<app-config>/profiles/<slot>/client.db`; the virtual legacy identity uses
`<app-config>/client.db` without moving its key. Mobile apps supply a private per-profile
path in their own app data directory. The random local slot is a filesystem name, never a network
identifier. A database records the Peer ID derived from its selected identity key on first open
and refuses a different key thereafter. A separate database per profile avoids accidental
cross-profile joins and keeps local deletion scoped to the selected slot. The Tauri admission gate
keeps identity leases through command work, closes admission and drains them before switching or
removing a slot. A separate session gate serializes MLS operations; see the
[desktop runtime audit](../architecture/ffi-design.md#current-desktop-runtime-ownership)
and [lifecycle contract](desktop-runtime-lifecycle.md).
Read-only multi-instance access is a later decision.

The identity key and the 32-byte MLS sealing key stay in the platform key backend, not SQLite.
`Device::seal` already encrypts the MLS signer, unused KeyPackages and all groups; only that sealed
blob enters the database. A mailbox write-token key is also a secret: its 32 bytes are
stored only under AES-256-GCM with the same sealing key, bound to the row's mailbox and day.
Message text, contacts and settings are plaintext in the local database under
the existing [device-at-rest threat decision](../security/threat-model.md#client-side-exposure).
The app uses its private directory permissions, platform file protection and backup exclusions;
desktop users need disk encryption for at-rest confidentiality. No user content, keys or Peer IDs
go into logs or migration diagnostics.

## Versioned records

Contact device observations retain the legacy signed `seen_version` and an exact eight-byte
big-endian `seen_version_exact`. New observations and confirmations write both atomically;
private linked-device snapshots carry the exact bytes in optional peer tag 21. Import/export
validate the pair; import cannot erase a higher local floor or forget equal-version device keys.
Legacy values below the signed maximum are recoverable; a clamped maximum
without exact bytes has an unknown unsigned floor and cannot restore trust below `u64::MAX`.
At that maximum, observation stays unverified until an explicit fresh comparison. Invalid lengths,
negative versions and mismatched pairs fail closed. Writer admission precedes device reads;
an enclosing transaction retains control of commit/rollback. Old development schemas without
the new column are not recreated or silently migrated.

SQLite databases use `user_version` 1 and one profile binding. There are no released clients or
supported existing databases, so pre-release schema changes replace this schema without a
migration. Existing development databases must be recreated or restored from a matching version.
The desktop no longer rewraps MLS snapshots or held tokens from the old device-derived sealing
key. A database with a missing sealing secret fails closed instead of silently creating a new one.

Every client SQLite connection limits an individual TEXT or BLOB value to 8 MiB before mapping rows
to Rust values. Unpaged list reads stop with `ResultTooLarge` instead of allocating beyond 100,000
rows; per-contact history, attachment and sticker reads stop at 10,000 rows. Queries with an existing
smaller SQL limit keep it. These budgets fail closed on a corrupt or externally modified local
database; they do not impose a new network message size or claim that a remote peer alone can write
arbitrary local SQLite values.

`current_chat_items` merges a pair's texts, photos and typed sticker fallbacks: legacy texts first in arrival order,
then original HLC, author, logical ID and group ID. `chat_rows` sorts and counts unread across all
three kinds. `last_attachment` or `last_sticker` identifies the newest media preview, using the same
HLC/author/message/group ordering as history; unread counts include every kind once.
Closed conversations remain listed while any text or media history exists. The desktop chat JSON
carries a photo as an entry with `photo` set: MIME type, clamped claimed shape, plaintext size, hours left and
the bounded preview, which a list row leaves empty. It never carries the key or the release secret.
Mobile apps still read `last_message`.

Attachment bodies carry a message-scoped logical ID and HLC. The Store has a separate
`chat_attachments` projection for verified descriptors, keyed by group, author and logical ID;
its direct write and pair read API preserve forwarded and local unread metadata across restart.
The pre-release schema includes `media_kind`: 1 for existing attachments and 2 for sticker
payloads. Photo history and latest-photo/unread queries filter kind 1 before ranking.
Media insertion shares identity/group validation, idempotence and cross-kind ID conflict checks.
`record_chat_sticker` and `current_chat_stickers` retain fallback metadata without a descriptor,
reject cleared-message replays and preserve unread state across restart. Originals references
include only hash-matching sticker descriptors; clearing one group preserves a blob still named
by another. Sticker deletion shares the text operation ledger and terminal placeholder: its
media row goes, a late original binds its digest/time without resurrection, and pending early
edits are discarded. The caller must sweep originals after committing media deletion, as after
Clear chat. Known stickers cannot be edited into text. The merged history includes stickers in HLC
order. Desktop JSON and UniFFI expose only identity/time, labels, pack/sticker hashes and local
status; no descriptor reaches a screen.
Android shows a localized text fallback without fetching, editing or forwarding it. Desktop
renders bounded native RGBA under the photo download policy, with the same fallback when pixels
are unavailable, and offers pack request/retry/cancellation controls. Desktop list previews show
safe sticker labels. Mobile list previews still use the legacy text field.
Session receive commits allowed attachments with the sealed MLS snapshot, inbox body digest
and ACK intent; the inbox no longer retains a second descriptor copy. A stranger's attachment
cannot create an initial message request. Sending also commits the descriptor, HLC, sealed MLS
snapshot and exact outbox writes together before network delivery. Each contact retains at most
10,000 text/media/sticker history items across their cataloged groups. An insertion past that bound
evicts the oldest by original HLC with key-based tie breaking in the same SQLite transaction, adds
its replay mark and cancels its unaccepted outbox write. Conversation, block, mute, identity and MLS
state are untouched, and there is no separate eviction notice in v0.0.1. Inbox and cleared-message
replay metadata carry local receipt/removal times and expire after 31 days, beyond the sender's
30-day retry window; until then an evicted or cleared message cannot reappear.
Originals of photos this device opened live beside the Store, in `originals/` of the identity's
folder, one file per blob hash (`store::originals`). The Store holds each attachment's key in the
clear, so a file is sealed anew under a key derived from the identity's sealing secret and the blob
hash, and a read checks it against the descriptor's plaintext hash. Reads stop at the 6 MiB sealed
blob limit plus one byte; an oversized, torn or foreign final file is removed before decryption. A
keep writes a unique same-directory `.pending` file, syncs and closes it, then atomically
renames it over the final path; Unix also syncs the directory, while other platforms do not guarantee
that directory entry across power loss. A failed or interrupted replacement therefore leaves the
previous or complete new sealed file, never a partial final. Pending files are not readable originals
and do not count against a contact; the next sweep removes them. Replacement temporarily needs space
for both the old and new sealed copies. `Store::sweep_originals` runs after each keep, Clear chat and limit change: it removes files
no `chat_attachments` row names, then the least recently read past the `kept_originals` setting
(256 MiB enabled by default, with a numeric 1 MiB–10 GiB byte budget). Each contact also has a
64 MiB LRU share; only an over-limit contact's older files are candidates. A hash shared with an
under-limit contact stays pinned so eviction cannot damage that contact, while the global byte limit
still bounds physical storage. Enabled state
and quota are one atomic, identity-local settings value; turning retention off remembers
the quota. Core APIs expose actual encrypted-file usage and explicit cache clearing, which
preserves history, saved packs and the preference. Clearing refuses unexpected directories
or symlinks before removing cache entries. The old MiB APIs remain numeric wrappers for
clients awaiting the new controls. Desktop Photos now exposes numeric MiB, measured usage,
Refresh and confirmed Clear; uncertain writes require readback. No released database exists: old development setting
encodings fail closed instead of being migrated. Confirmed identity removal clears its database,
`originals/` and `sticker-packs/` subtrees as part of the owned slot folder. Unknown slot entries
still block recursive cleanup.

A ready Desktop slot can also contain one `identity-avatar` cache file for the picker, switcher and
Settings ID list. Its clear 32-byte prefix names the thumbnail hash; the bounded JPEG is sealed under
a key derived from that hash and the slot's existing sealing secret. Photo edits invalidate the file
before changing the draft, active avatar reads refresh it, and identity removal deletes it with the
slot folder. Reading another identity never opens its Store. Missing keys, oversized, torn or foreign
cache entries are removed or ignored and retain the letter fallback. This cache avoids inactive-store
locking and network reads at the cost of one encrypted thumbnail per local identity.

Saved sticker packs use identity-local `sticker-packs/<PackID>` files and the same sealing
secret as photo originals. The pack content is shareable; local sealing protects the saved
collection. Keys bind the owner, pack ID and canonical record digest. Reads authenticate and
fully revalidate the pack. Reads/saves leave corrupt files and files opened with a wrong key untouched.
An existing SQLite writer transaction serializes quota checks and atomic file publication;
no pack BLOB or index is stored in SQLite. The fixed 300 MiB quota counts actual file bytes,
including headers and interrupted temporary files. Nothing is evicted automatically. Files are
synced before rename (and the directory is synced on Unix). A crash can leave a temporary file
consuming quota. Desktop refuses to regenerate a missing sealing secret while pack files exist.
Collection metadata is returned in pages of 32 entries ordered by PackID, with a continuation
cursor. Only one selected pack is decoded at a time; no images are retained by the listing.
Unreadable pack IDs remain visible with individual errors. Unrecognized filenames, including
interrupted writes, are counted separately. Each page scans the directory again; concurrent
saves can appear on refresh. The core also offers explicit removal by PackID, including corrupt
content without its sealing key. It uses the same writer lock as save, refuses symlinks, keeps
unrelated/pending files, and returns false for an absent pack. Unix directory sync follows unlink.
A later sync/commit error cannot restore the file; callers must refresh before retrying. This is
best-effort removal of this local copy. Desktop now offers a per-pack confirmation, including
unreadable entries, and refreshes the collection after success or ambiguous failure.
`sticker_recents` keeps at most 20 device-local PackID/hash/emoji choices, ordered by the
validated own-send HLC with deterministic ID/hash/emoji ties. Only a new local outbound sticker updates
it, in the same history/MLS/outbox transaction; receive, own-device copies, replay and failed
staging do not reorder it. The clean emoji preserves choices sharing identical pixels; pack names
and media capabilities are not stored. Reads revalidate the label. History clearing leaves this
local keyboard preference intact. Desktop resolves these choices against validated saved packs,
matching both hash and emoji, in pages of at most eight safe 96 px thumbnails. Missing or invalid
packs are skipped without deletion; other storage errors remain visible. Only one full pack is
retained during the bounded scan, and identity transitions abort it.
The initial schema also has `sticker_uploads`, keyed by kind and plaintext hash: kind 1 is
an individual WebP, kind 2 a whole validated pack record. It keeps owner-only attachment
descriptors (including release capabilities), charged sizes, expiry and a reservation token;
no media BLOB is stored. An immediate writer transaction reserves at most 16 MiB in node
accounting units, including GCM overhead, across pending and confirmed kind-1 uploads.
Kind-2 descriptors require zero shape/preview, application/octet-stream and at most 6 MiB
including GCM tags; node owner quota bounds their actual uploads. They never consume the
single-sticker application cap or accept a kind-1 completion. Pending
work resumes the same descriptor for eight days; confirmation retains it seven days, with
refresh during its final day. A reservation token rejects stale confirmations even when the
ciphertext is unchanged. Clock rollback and corrupt descriptors fail closed. Only expired
ledger metadata is pruned. Session sends from saved packs now use the shared node upload path;
only the owner ledger retains the release capability. `sticker_shared_packs` records the exact
peer/PackID pairs this owner shared, atomically with own sticker projection. Incoming stickers do
not grant permission. Historical proof survives Clear/Delete but alone cannot authorize a response;
open/block checks and saved-pack existence are still required. Versioned records in `settings` link
each staged response to its sharing peer by the exact outbox mailbox and envelope ID. This works
with the v0.0.1 schema as it stands. Outbox maintenance prunes links when writes are accepted or gone.
The shared forget operation removes the peer's historical proof, pending jobs and response writes
that have no recorded node acceptance in one transaction. It retains accepted
writes and their rolling cooldown. The native session serializes the operation with active delivery.
The chat action **Forget shared packs** asks for confirmation on Android, iOS and desktop.
The Desktop prototype exposes the same confirmation state. The action affects only the
active ID on this device. The recipient retains copies already delivered.
`sticker_pack_requests` bounds outstanding intent to 64 peer/PackID pairs per identity. It keeps
the clicked received sticker's hash and a random generation token. Staging rechecks the exact
received row, catalog, block and open state under an immediate writer transaction, then commits
intent, MLS snapshot and exact chat-scoped outbox writes together. Retry preserves the first hash
and token; retirement compares the token so an old save cannot clear new intent. Retirement does
not revoke already queued mailbox writes. A nullable bounded `answer` holds the first canonical
peer descriptor admitted for that outstanding request. It commits with MLS/inbox/ACK; unsolicited,
cross-peer and blocked/non-open answers keep only an inbox digest and ACK. Stored descriptor
reads require the request token and an open/unblocked pair. Corruption rolls back admission.
Admitted downloads retain a typed fetch/invalid/quota/storage failure, saturating attempt count
and 1 s..1 h retry deadline across restart. Due lists contain at most 32 metadata-only jobs.
Duplicate answers cannot reset backoff. Explicit download retry rotates the generation while
retaining the first answer and clicked hash; stale workers cannot defer or retire that retry.
An explicit fresh-answer request instead rotates generation and clears the old answer/failure
with new exact tag-15 outbox writes and MLS in one transaction. It retains the clicked hash
through low-level single-group cleanup. Full pair-wide Clear chat instead cancels that peer's
pending pack requests atomically with history/unsent writes, including the own-unmatch clear path.
Saved packs, local recents, historical sharing and already accepted mailbox writes remain.
Late answers cannot restart cancelled intent; stale fetch/save callbacks cannot finish newer work. Failed staging preserves the old descriptor and sealed snapshot;
advanced in-memory MLS is invalidated and restored from the committed snapshot.
Desktop pack actions now stage Request/Fresh locally without requiring a live node. The common
mailbox pass owns delivery. Initial Request is idempotent; Retry/Fresh/StopWaiting compare the
viewed generation. StopWaiting only retires local acceptance and does not recall queued writes.
Session receive now routes outer 15/16 through these atomic Store operations. Allowed-chat
controls remain eligible for common delivery receipts and are consumed before UI/history.
Dedicated Session staging now binds a selected received MessageKey or current response job
to the same encrypted outbox/MLS commit. Failed local commits invalidate advanced in-memory MLS;
reopening restores the saved snapshot. Requested-pack saving now rechecks the current token,
clicked hash, PackID and open/unblocked pair under the saved-file writer lock. Publication and
pending retirement share that transaction, including an already saved file. A failed SQLite
commit after rename preserves intent; retry revalidates that file and finishes idempotently.
The core download worker processes at most four due admitted answers per call, checking stop,
current intent and conversation permission. It first revalidates any existing local file; otherwise
it uses the photo attachment fetch path, full pack validation and clicked-hash binding before
publication. Failures keep typed retry status. Blocked/closed pairs retire current intent; missing
joined groups defer fetch. Desktop mailbox passes run both bounded workers on their configured
node under the identity/session lease and stop callback. Completed saves contribute to the local
refresh count, while notifications still follow unread history rows. The desktop exposes local
request status and explicit Add/Retry/Fresh/Stop actions; stale actions require status readback.
`sticker_pack_responses` keeps authorized response generations, their group, retry deadline,
attempt count and last successful response time. Request admission checks historical sharing
proof and open/block state inside the MLS/inbox/ACK commit. At most 64 jobs may be pending,
and due reads return 32. Duplicate requests retain token and retry deadline. Retry timing reuses
the outbox's 1 s doubling schedule capped at 1 h. Response completion requires a current job
token, shared/open/unblocked pair, nonempty exact writes and a regular saved-pack file checked
under the pack writer lock. The response outbox and last-success time commit atomically;
failures or stale workers cannot advance the rolling 24 h cooldown. Retiring unavailable-pack
work preserves the previous success time. Dedicated Session send wrappers deliver only after
this commit. The core response worker now handles up to four due jobs with a stop callback.
It loads validated saved files, reuses owner descriptors and the photo upload transport, and
binds even confirmed descriptors to immutable plaintext/ciphertext hashes before reuse.
Transient read/upload failures retain scheduled work; missing/invalid packs retire only the job.
After local stage failure it restores committed MLS before continuing. Desktop polling now runs
these bounded workers after mailbox pages.
The shared originals path already retains hash-matching sticker descriptors. Actual-file tests
cover restart, validated first-frame pixels, shared photo/sticker LRU, cache off and cleanup after
the last chat reference; saved packs remain untouched. Desktop `chat_sticker_frame` now reads
kept bytes or a validated saved pack before network, follows photo automatic/tap policy and
returns only bounded RGBA. It binds the viewed identity and current selected message around I/O;
the session gate serializes sealing-key creation without holding it through media fetch. WebView
canvases draw validated pixels for visible stickers; view/identity guards discard stale completions.

A blob hash cannot key a chat message because the same photo may be sent twice. No
migration is needed before the first app release.

These are the logical tables. Exact SQL and indexes belong to the storage implementation and its ADR.

| Table | Durable content | Key / invariant |
| --- | --- | --- |
| `profile_binding` | Derived Peer ID and store format | Exactly one identity per database; mismatch fails closed. |
| `mls_state` | One current sealed device blob | Replaced atomically with every operation that changes MLS state. |
| `conversation_groups` | Group ID and verified peer association | Registered with the sealed state and Welcome outbox; reopen rejects a missing group or peer mismatch. |
| `inbox` | Mailbox and envelope IDs, processed message or event, ack-pending bit, local receipt time | `(mailbox, envelope ID)` is unique; duplicate delivery never shows twice. Entries expire after the 31-day replay-retention interval. |
| `chat_messages` | One current text or deletion placeholder per `(group ID, verified author Peer ID, logical message ID)` | The initial schema includes nullable original HLC, a device-local unread flag and a forwarded-text marker. A received forwarded text keeps the verified MLS sender as author; the marker survives restart and later edit/delete, and an ordinary text cannot reuse its logical ID. Accepted incoming text starts unread; own text stays read. `Store::mark_chat_read` clears the current unread rows for one peer across its MLS groups in one transaction without sending a read receipt. Edits and deletes keep the flag; `Store::clear_chat_pair` removes the flagged rows of every group for that peer in one transaction, preserving the conversation state and replay marks. Legacy tag-1 text has no original time; its `arrival_order` is a local, never-reused SQLite row ID for stable fallback ordering after Clear chat, not a sent timestamp or cross-device order. A received tag-12 original records its HLC, including after an edit/delete placeholder; conflicting time for the same logical ID is refused. SHA-256 of the original text identifies duplicate deliveries after an edit/delete without retaining another text copy. Store orders edits by `(HLC, device key, operation ID)` and treats delete as terminal, including when it arrives before the original. Chat operations and private interactions share one persisted HLC; rejected operations roll back clock changes. `Session::receive` uses `stage_chat_inbound` to commit this projection with the sealed MLS snapshot, inbox dedupe and pending ACK; the inbox retains only a body digest for text, forwarded text, edit and delete. The Store also provides `stage_chat_outbound` to commit an own text/forwarded text/edit/delete projection with exact outbox writes and sealed MLS state before network delivery; Session stages sends through this path. `Store::current_chat_messages` reads all current texts and deletion placeholders for one peer across cataloged groups, with optional original HLC and local unread flag; it orders legacy rows by local arrival and timed rows by original HLC, author, logical ID and group ID. `Store::chat_rows` reads per-peer state, latest current message/time and local unread count in one list query, keeping empty conversations after Clear chat. |
| `chat_attachments` | One encoded, validated media descriptor per `(group ID, verified author Peer ID, logical message ID)` | Incoming and own attachments have an original HLC and independent local unread and forwarded flags. Replay with other bytes or an ID already used by text is refused in either direction. Pair reads decode the descriptor and validate its stored ID, HLC and flags. Session receive and send project atomically; own outbox delivery advances from pending through node accepted and device received. Mark read and Clear chat update attachment rows with text in one transaction, preserving replay marks and cancelling unsent outbox writes. Merged Chats ordering remains planned. |
| `chat_operations` | Operation ID, target ID, sending device and SHA-256 body digest; replacement text or an encoded early reaction only while the original is missing | Same group and author cannot reuse an operation ID with different content or device. At most 64 unresolved operations exist across the profile; the 65th is refused until an original resolves pending work. Early reaction payloads include their outer tag-17 byte. The original resolves edit/delete and tag-17 reaction records through their respective resolvers, then clears their pending payloads. |
| `chat_cleared` | `(group ID, author Peer ID, message ID)` and local removal time for Clear chat or quota eviction, no content | A text, attachment, edit or delete naming a mark is discarded and still ACKed; the mark outlives restarts and expires after 31 days. |
| `outbox` | Exact signed envelope bytes, mailbox, retry schedule and attempts; whether the row waits for a receipt and when a node first accepted it; which node accepted the latest copy and when; an optional expiry time; the chat group of a chat write | `(mailbox, envelope ID)` is unique; Clear chat drops unaccepted chat writes of its group; retry reuses bytes and ID. A receipt or presence row leaves on acceptance; any other row leaves on its receipt or 30 days after acceptance. A row past its expiry, set only for presence (2 hours after it was drafted), is given up unsent. |
| `settings` | Typed, versioned per-profile values such as view sending and the bounded mailbox fetch cursor; the blobs of the owner's profile photos, one row per hash | Per profile; a photo blob stays while the current draft or retained publication references it; the cursor row binds an opaque 1–64 byte position to one node Peer ID and an empty value means start at the head. The planned app lock is app-wide and its PIN verifier belongs in platform-protected storage, not this table. |
| `pass_history` | Peer identity and current local pass state | Never published or included in a signal. |
| `interaction_ledger` | Applied like, unlike and view events with sender device and exact payload | `(sender, event ID)` is unique; a replay with other bytes is refused. |
| `like_state` | Latest like or unlike per sender and target | Replaced only by a greater `(HLC, device, event ID)`. |
| `view_days` | UTC days on which one profile viewed another | One sent view per peer per day; received views are recorded regardless of the send setting. |
| `held_tokens` | Own token key per owner mailbox and UTC day, sealed, and the owner's signed WriteToken | `(mailbox, epoch)` is unique; a retry returns the same key. |
| `issued_tokens` | Token keys this profile signed, per contact, with a revoked bit | `(mailbox, token key, epoch)` belongs to one contact. |
| `peers` | Local block, mute and favorite flags, a local contact name and the device keys a verified contact listed per peer identity | Never published or included in a signal; shared with own devices in their private group, with an HLC per block, mute, favorite and name; absent means all flags are false, no name and unverified. The local name, at most 64 characters of clean text, replaces the profile's public name; the public name is shown with the verified or unverified mark. A profile listing a device not seen at verification clears the mark until the safety number or QR code is compared again ([ADR 0004](../decisions/0004-identity-keys.md)). |
| `presence` | Per peer identity, when presence was last sent and the latest received presence HLC | Sent at most hourly to an unblocked match; received presence from a blocked peer or non-match is dropped before its HLC is observed ([presence](presence.md)). |
| `chat_groups` | Typed local API: own membership state, epoch, name, description, avatar descriptor, pinned message, permission bits, mute and favorite flags with HLC and device | One row per group ID; a group ID is never also in `conversation_groups`. Properties update only at the same/newer epoch; flags use HLC/device LWW. Verified MLS commits are a later stage. |
| `chat_group_members` | Typed local API: role, membership state (invited, member, left, removed, pending approval, banned), join source/link, member card and its authority | `(group ID, Peer ID)` is unique; at most one current owner per group; indexed by Peer ID for blocking and profile removal. Epoch and card authority reject stale updates. |
| `chat_group_links` | Typed local API: invite link ID, sealed secret, creator, creation and revocation epoch, expiry, use limit, approval flag | `(group ID, link ID)` is unique; revocation is monotonic. Uses are counted from members joined through the link when membership operations land. |
| `chat_group_pending_join_requests` | Bounded canonical join request bytes keyed by `(group ID, requester, request ID)` | Exact replay is ignored; pending state survives restart with a 16-byte OpenMLS group ID and is deleted only by the successful membership Commit. |
| `chat_group_join_requests` | Accepted join request dedupe keyed like the pending table | The accepted row is written atomically with membership and prevents adding the same request twice. |
| `chat_group_cursors` | Typed local API: per node, the read position in the current epoch topic of a group | `(group ID, topic, node)` is unique; `(epoch, seq)` never moves backwards. The topic address is stored nowhere else. |
| `chat_group_mentions` | Typed local API: messages that mention or answer the owner, with an unread flag | Keyed like `chat_messages`; removal with the message and by Clear chat is a later stage. |
| `chat_group_events` | Typed local API: system feed lines such as a member added or a name changed | Appended in local `event_order` and read by `after_arrival`, then order; Clear chat removal is a later stage. |
| `mls_group_state` | Reserved, not used by code yet: sealed MLS state of one large group with a revision | Sealed with the `mls_state` key, bound to `(group ID, revision)`. |
| `chat_reactions` | Per-reactor emoji, operation freshness, removal tombstones and local unread and delivery status. | Targets are live text or attachments. The primary key indexes the message, reactor and emoji. Removing or clearing the target removes its reactions. Pair and standalone-group read transitions clear only their own unread flags. |
| `reaction_recents` | Emoji and their last-used HLC. | Both reaction tables accept 1–64 UTF-8 bytes per emoji. Reactions use the existing signal envelope class with the current bootstrap schema. |
| `read_marks` | Per chat group and peer, the latest peer text a read receipt was sent for and the latest own text the peer has read | Order is `chat_messages` row order; a mark only moves forward, and a receipt from a blocked peer or naming an unknown text is dropped ([read receipts](read-receipts.md)). |

`send_profile_views` defaults to false when absent; `send_presence` (presence audience: on is
matches, off is nobody) defaults to true; `send_read_receipts` defaults to false. The stored
value is versioned and must be a single byte 0 or 1; an unknown version or value returns an
error rather than silently enabling signals. An absent pass record means no pass. Pass/undo
updates carry a persisted HLC timestamp; an older update cannot overwrite a newer local choice.
Each profile database owns its settings and pass history; neither is published to bootstrap.

`profile_work:<bits>` settings store per-target proof-search resume cursors: format version 1 and
exactly eight big-endian nonce bytes. Unknown formats/lengths fail when that cursor is read.
Search happens outside SQLite writer ownership. A short transaction merges only a monotonically
advanced cursor or a stronger completed proof into the latest draft, preserving fields/photos and
an existing sufficient proof. Pending cursors never occupy `Profile.pow_nonce`/`pow_bits`; those
remain a proof pair. Cursor and draft writes roll back together. Native and desktop solvers share
this core API; unrelated targets do not consume each other's resume positions.

Own publication prepares an owner-bound `ProfilePublication` with draft and visibility in one
read snapshot, before network work. Its request can acquire this device's certificate/binding without
changing the baseline. On exact readback, an immediate transaction overlays current value changes
against that baseline, preserving independent scalars and whole location/income/birth/seeking/photo/
device-directory groups, including employer fields and interests. Current removals never get a blind
device union. The stronger proof pair survives. A newer version/visibility or conflicting equal
completion refuses local mutation; remote publication may already have succeeded. Draft, exact
search record (or higher hidden tombstone), hidden flag and protected blob pruning commit together.
The outcome returns exact published data separately from the current draft and pending flag.
Legacy wrappers capture at invocation; foreground native/Tauri callers use the earlier prepared API.
Foreign imports, linked-device adoption/revocation and adapter pending UX remain migration work.

`search_publish` holds the search publish window: the last time search nodes accepted the profile,
the time a `RATE_LIMITED` reply holds it until, both as big-endian Unix seconds, then the newest
signed profile not yet sent, if any. It is sent once 10 minutes have passed since the last send and
the hold has ended, also after a restart ([bootstrap](../architecture/bootstrap.md)); a held
tombstone is sent at once. Queue hold/ACK/backoff updates acquire the immediate writer before
reading state. The separate format-1 `search_profile_head` stores an eight-byte big-endian version
and 32-byte SHA-256 of the signed record; it survives ACK and restart. Legacy queued records
supply the marker on the next write. Same-owner signatures and decodable payloads are required;
older holds and acknowledged duplicates do not requeue, equal-version byte conflicts fail closed.
ACK timestamps and retry deadlines never decrease, and duration rounding saturates. Readers use
one SQLite snapshot for both settings. `publish::hide` signs a search-only tombstone, holds it for search
and sets `profile_hidden` (a one-byte flag; absent means shown), and the next
`publish::publish` clears it. The last ordinary signed profile stays at store nodes, so someone
with the Peer ID can still find the device list and KeyPackages and start a chat. The hidden
draft advances to the tombstone version; unhide publishes a still-higher ordinary version to
both services. Local hide reads the latest draft under an immediate writer transaction, preserving
its current fields/photos/devices and the stronger proof pair. Its version exceeds the request,
current draft, observed own-profile and remembered search versions; exhaustion is refused without writes.
Draft, signed search tombstone and hidden flag commit or roll back together. The request supplies
initial fields only when no draft exists. Withdrawal prepares its tombstone from one snapshot of
current/request/remote/observed/search version floors, using checked advancement and the stronger
proof pair. After verified network readback, one immediate transaction preserves current draft
fields/photos/devices and a stronger proof while committing version, search tombstone and hidden
flag. A superseded completion or equal-version search fork leaves every local projection unchanged;
the remote tombstone may already exist. The remembered exact signed-record digest also identifies
this installation's withdrawal after ACK when a stronger local proof would rebuild different
tombstone bytes, allowing the next publication without a false foreign-profile conflict. A different
same-version tombstone still counts as foreign; canonical equality supports legacy state.
Best-effort remote photo-list release stays at the accepted
tombstone version and never advances past a refusal. Foreign-profile imports and device-adoption/
revocation prefixes still need their own projection migration. Every publication/media retry
version advance is checked: an exhausted counter fails explicitly without wrapping. Visible
adoption accepts a remote version of `u64::MAX`; hidden adoption must advance it and refuses
before photo fetching or draft replacement, while earlier link-state import remains applied.
Identity removal publishes a final
tombstone to profile storage and search. A client that observed that final
profile-store tombstone refuses later versions; nodes retain tombstones for their configured
TTL under [ADR 0011](../decisions/0011-best-effort-deletion.md), so this is not a permanent
network-wide ban. Public fields remain fetchable by known Peer ID while merely hidden.

The core exposes private favorite flags and a stable saved-peer list that omits blocked
peers without erasing their favorite state. Changing a favorite uses `PeerChange::Favorite`
through the existing own-device group, never a like to the saved peer. Favorites survive
reopen and are included, with their HLC, in linked-device state. Client controls and native
end-to-end verification remain planned.

Private contact notes use `PeerChange::Note` on the same own-device path. The initial
limit is 2000 Unicode code points; text retains case and LF line breaks, with clean
NFC text on every line. Empty text is a stamped clear, so an older update cannot
resurrect it. `peers` keeps the note, its HLC and authenticated sender device key;
link snapshots preserve all three and advance the local clock past the note.
The codec, store merge and snapshot import reject invalid text. Notes never enter
public profiles, search records or messages to the contact. The shared Linux/Windows shell exposes local `contact_note` and synchronized
`set_contact_note` commands with an identity lease. Loaded contact profiles have a
separate private editor with explicit save/clear and retry; unsaved text is discarded
when leaving the profile or switching identity. Native end-to-end verification remains planned.

A linked device starts from a copy of the local state: peers (blocks, mutes, favorites, contact names, seen
devices, verified marks), likes in both directions, passes, the interaction clock and the hidden
flag ([ADR 0040](../decisions/0040-device-linking.md)). The clock goes past every copied row, so
later events are not lost to last-writer-wins. Private field changes compare
`(HLC, sender device key, field value)`: the device key resolves concurrent clocks,
and the value is only a stable fallback if one device reuses a clock with conflicting
content. The authenticated MLS device key is stored per field and copied when linking.
A lone local change without an own-device group may have an empty actor; HLC remains
primary. No extra network payload field is needed. A newer clock always wins,
regardless of actor or value. Later blocks, mutes, favorites, names, notes and passes travel in the
private group of own devices ([chats and matches](chats-and-matches.md#own-devices)). A device list change keeps a hidden profile hidden:
it publishes to profile storage and holds a newer tombstone for search.

Signed-record sequence for one identity (each record is owner-signed):

| Action | Profile store | Search index | Local state |
|---|---|---|---|
| Visible at version `v` | Ordinary `v` with devices | Ordinary `v` | Shown |
| Hide | Keep ordinary `v` | Tombstone `v+1` | Hidden, with a pending withdrawal until a search node accepts it |
| Unhide | Ordinary `v+2` | Ordinary `v+2`, after the search rate window | Shown, with search publication pending until accepted |
| Remove while visible | Final tombstone `v+1` | Tombstone `v+1` | Key erased only after acceptance or explicit Remove anyway |
| Remove after Hide | Final tombstone `v+2` | Tombstone `v+2` | Key erased only after acceptance or explicit Remove anyway |

The two signed states are distinguished by where the tombstone is published; no new Profile
field is needed ([ADR 0036](../decisions/0036-search-visibility.md)). An ordinary profile after
a **search-only** tombstone is allowed. A client that has seen a **profile-store** tombstone
treats that identity as deleted and refuses later versions. Old or uncooperative nodes may
still serve a profile after deletion; tombstones
expire under the operator's configured TTL, so the UI promises withdrawal only on a
best-effort basis. A failed search withdrawal must remain pending and retryable rather than
claiming network disappearance.
`search::publish_due` sends it to the given search nodes; a `STALE` reply counts as accepted, and
with no node accepting, the longest `RATE_LIMITED` wait holds it. The Linux desktop shows the
minutes left (`Store::search_profile_minutes_left`) and sends a due profile while it runs and on
start. `search_heartbeat` (format 1)
holds the big-endian Unix second at which the next heartbeat is due: a random second of the UTC
day after a node last accepted one, so app opens do not set the time. `search::beat_due` sends
one with that day's proof of work only once it is due and the profile is not hidden, and a
`RATE_LIMITED` reply (two already that day) counts as accepted.

Like/unlike/view event ordering and match derivation belong to the
[interaction state](private-interactions.md); a match is derived from durable events rather than a
separately authoritative boolean. Chat history and outgoing work share this store so a failed
network attempt does not discard the user's message.

Opening verifies the bound identity and schema version. A different version, invalid binding
or corrupt database fails closed; it never silently creates an empty replacement at that path.
Pre-release schema changes do not migrate development databases. Once a released client needs a
schema change, decide its compatibility and backup policy then. Copying a live WAL database file
alone is not a consistent backup: stop and checkpoint the store first, or use SQLite's backup
mechanism. Restoring an old snapshot must not silently roll MLS state back over a newer one; the
app must require explicit recovery and re-establish sessions before sending.

## Crash and network ordering

```text
Send:    create MLS ciphertext → seal changed MLS state → commit seal + exact outbox bytes
         → send exact envelope → mark delivery after the required receipt
Receive: decrypt/process → seal changed MLS state → commit seal + inbox/dedupe + pending ack
         → acknowledge mailbox → mark ack complete
```

The store commits before each network side effect. A crash after a send can replay the same
envelope ID and bytes; the mailbox put is idempotent for that ID. A crash after processing but
before ack sees the durable inbox row and acknowledges without showing the message or applying
MLS state twice. The database transaction is the boundary between MLS state and queue state;
neither may be saved alone. Outbox entries remain until the protocol's delivery receipt, not just
a node's acceptance, and use bounded backoff. Mailbox expiry and signal eviction still mean a
recipient can miss an event; reconciliation remains necessary.

### Session recovery contract

The app owns one active `Device`, its loaded `Group` handles, the selected identity slot, the MLS
sealing key and the SQLite `Store` together. `stage_group` atomically records a new group's ID,
its verified peer, the sealed Device and all prepared Welcome writes. On restart, `load_groups`
uses pair-conversation catalogs and metadata `chat_groups` IDs to restore every group from the
unsealed Device and refuses a missing group or an unrelated live peer binding. Metadata-backed IDs
keep group-chat membership operations available after reopen without treating pair catalogs as a
complete group inventory. An established conversation may retain only owner devices after
its partner loses every device: restoration preserves the original catalog association rather
than treating authorized removal as corruption. Initial registration still requires the named
partner, and this retained association never authorizes a new device or bypasses verified-profile
checks. It opens the identity key first, then the matching database, then
`Device::open` with the key unwrapped from the platform backend and `load_groups` for each
conversation. A missing or inaccessible key does not start network work. Never keep a
group handle from the previous device after reopening a snapshot.

For **send**, `Session::stage_text` creates a caller-visible logical ID, calls `chat::message` to
advance MLS state in memory, prepares one signed envelope for each device delivery, seals the
changed `Device`, and calls `stage_chat_outbound` with the own text projection and *all* prepared
envelopes before any network put. `Session::send_message` stages this first, then attempts
`Node::put_prepared`; `retry_due` sends queued writes after a failed put. `stage_edit` and
`stage_delete` similarly draft an operation ID/HLC and commit the new current projection with MLS
and exact outbox writes; the send wrappers then attempt delivery. `Session::chat_message` reads the
current state. The app has not wired this adapter yet. If sealing or staging fails, send nothing
and mark the in-memory session unusable. Reopen the last committed snapshot (or require a restart) before any further MLS
operation; retrying encryption on the advanced in-memory group could reuse state or diverge from
disk. A node's successful put (`Store::accepted`) only schedules the next delivery check, 1 h
later and doubling up to a day; it does not remove the outbox entry. `Store::receipted` removes it
when the recipient's receipt arrives, and `expire_outbound` gives it up 30 days after the first
acceptance. A receipt also names the nodes that dropped earlier writes to the same mailbox: rows
still waiting whose latest copy was accepted over a minute before the first acceptance of a
receipted write. Those rows become due at once and each copy blames its node only once;
`Session` lowers that node's score. `Store::accepted_by` tells a resend which node to try last.
Receipts themselves are staged with `stage_receipt` and leave on acceptance.

For **receive**, compute the device mailbox from its key and check `Store::has_inbox` before any
MLS processing. An already processed ID only needs a pending ACK retry. Process **one** new
envelope, seal the changed `Device`, then commit its inbox record, application event and ACK intent
with `stage_inbound` (or `stage_chat_inbound` for text, edit and delete). Only after that commit
may the UI show the event or `Node::ack` the ID. On a storage failure, neither show nor ACK it and
invalidate/reopen the in-memory session.
`Session::receive` implements this per envelope; the batch `chat::receive`/`apply_all` must not be
wired to `stage_inbound`, because it applies several MLS mutations before returning ACK IDs. A
Welcome's group and its single other owner enter the catalog in the same commit. The group of only
the owner's own devices enters it under the owner and never shows as a chat. A metadata
`chat_groups` entry follows verified group membership instead of the pair request/match state;
messages for an ID absent from both catalogs remain refused with `GroupMismatch`.

`Event::Gap` and `Event::UnknownOwner` stay unacknowledged and unrecorded until the missing commit
or verified profile arrives. Unknown group messages likewise remain in the mailbox. Refused
envelopes can be ACKed only after a durable refusal/deduplication marker (`InboxKind::Refused`,
with the previous MLS snapshot kept); the UI must not show their bytes. Cross-check of a second
replica must pass its union through the same per-envelope deduplication path; it does not yet.
The current fetched `Envelope` omits its class, so private signal dispatch needs a separate
transport change; this chat checkpoint handles ordinary MLS messages only.

The first integration tests must inject a store failure after MLS send and receive mutations,
reopen the last snapshot, and prove the unsent/outstanding envelope can be processed without
duplicate display or premature ACK. They must also restart after a committed send, retry exact
signed bytes, and restart after a committed receive before ACK.

### Catch-up runtime

The platform runtime owns one catch-up job, sharing the active slot's `Session` lock with
foreground chat commands. On desktop a runtime thread runs a pass every 60 seconds under the
[active-slot lease](desktop-runtime-lifecycle.md), held through its network calls, because a
hidden view's timers may be suspended. Mobile runtimes (planned) use the same foreground
contract when the app opens or resumes; OS background opportunities are best-effort and are
not a delivery guarantee.

The desktop WebView requests an immediate pass when Chats opens, and after each runtime pass
it re-reads the rows of its current identity. That notification carries only a changed-event
count, or null after a failure, so a late pass has nothing to render under another identity.
It is a direct script call rather than a Tauri event, which would need a capability that the
desktop does not grant.

A pass calls `retry_due`, then reads mailbox pages through the durable inbox and ACK path. The
first runtime pass runs one period after launch. Slot open, reconnect, resume and due outbox
deadlines have no wake of their own: each waits for the next pass, at most 60 seconds, unless
Chats opens first. A failed pass waits for the same fixed period without jitter. The durable
outbox keeps its own per-envelope backoff, so a restart does not rewrite send deadlines. Each
network request uses the client's 15-second timeout, and a pass stops before the next page
once a switch starts, so the switch can drain it without aborting an MLS mutation before its
Store transaction settles.

Each pass reads up to eight pages and a resolved unknown owner restarts from the head, so an
unresolved first-page envelope cannot hide later mail; see
[client pagination](#mailbox-pagination). Cross-replica union and reconciliation remain
separate work.

| Owner | Benefit | Cost |
|---|---|---|
| Platform runtime job (chosen) | Runs while the desktop WebView is hidden and shares the active-slot lease and Session lock. | Requires wake scheduling and lifecycle wiring on each platform. |
| WebView timer | Reuses the existing Chats poll. | Suspension and slot switching can delay or misroute work. |
| Always-running service | Can attempt delivery while the app is closed. | Adds platform permissions, battery cost and lifecycle complexity without a portable guarantee. |

### Mailbox pagination

Bootstrap now accepts an optional cursor in the owner-signed `Fetch` and returns the
last emitted position in `MailboxResponse`. A cursor encodes a version, envelope class
and local SQLite sequence number. The node validates its shape and selects records
strictly after `(class, seq)` in its existing message-before-signal order. It sets
`more` when another record follows the returned byte/record-limited page. The cursor is
only a position, not an ACK or authorization token; the signed fetch and fresh
connection nonce remain mandatory. Old requests still fetch from the head. A node
that ignores the new field returns no next cursor. Legacy `Node::fetch` still
returns that first page; `Node::fetch_page` reports a non-advancing reply if
`more` is true, so the pagination caller cannot loop over page one.

The Store has one profile-bound cursor setting: `save_mailbox_cursor` records an
opaque 1–64 byte cursor with the responding node's Peer ID and the owners whose profiles blocked
earlier pages, `mailbox_cursor_for` clears it on holder switch, and `clear_mailbox_cursor` resets
to the head. Corrupt format, Peer ID, owner IDs or length fails safely. `Session::receive_page`
calls these APIs after the page's per-envelope commits, ACK and receipt attempts; it returns
events and whether another page is due. A crash before cursor save replays a
page through inbox deduplication. A crash after save resumes after the
committed page. If the node changes, the client clears the cursor and starts from
the head; sequence numbers have no meaning across holders. A page holds at most 20
records. The desktop catch-up pass reads up to eight pages per call while `more` is
true, and the next pass resumes from the saved cursor. It checks the active-slot
transition flag before each page and never interrupts an MLS/Store transaction.
A per-envelope stop within a page is planned. An envelope from an unknown owner stays
unacknowledged without hiding later pages. Once that owner's profile enters the cache through any
path, the next fetch returns to the head before later texts of that owner can open and push the
earlier ones past the ratchet's out-of-order window. Once `more` is false, the cursor is cleared
and the next scheduled check starts from the head, which also finds inserts with reused
or earlier sequence numbers. Deletion or eviction of the cursor row does not
invalidate the strict `>` position query. A new message inserted behind the cursor
is reached on a later head pass. A non-advancing or malformed cursor is an error,
not a reason for an unbounded refetch loop.

### KeyPackage recovery boundary

A device needs an available KeyPackage on a node before a new peer can create its MLS
group. Desktop and common native publication send four single-use packages with the device's first
profile publish, then one reusable last-resort package; repeated saves do not repeat the initial batch. Bootstrap consumes one before replying to a fetch, per holder and
allocation slot, and returns `NOT_FOUND` when stock is empty; it allows at most 20
unconsumed ordinary packages per device. `Session::refill` requests *write tokens*
from existing groups, not KeyPackages, and the single-use batch is never refilled.

A published device stays invitable while it is active, without changing its identity
or creating a second device. Publishing the profile precedes package publication.
Generate and seal
private package state before any node publish; a failed publish may leave unused
sealed keys but must not leave a public package without its private key. Never use a
newly generated package after a failed local transaction. A repeated node publish
of the same signed package must not unconsume it.

The availability floor is one MLS last-resort KeyPackage per device, published after the
profile and initial single-use batch. Both the node and OpenMLS support reusing it for
multiple Welcomes. `Session::keep_last_resort` replaces it 20 days after publication,
ahead of its 30-day expiry; the catch-up pass calls it, so an owner back from a longer
offline period replaces it on the first pass. It seals the private MLS state, then saves
the revision, rotation time and exact signed record in the `settings` table, and only
then publishes. A lost reply or restart repeats that record until a node confirms it.
The revision is the previous one plus one, floored at the Unix time so a wiped store
still supersedes what a node holds. The profile save waits for the confirmation and
reports its failure. The device certificate is fixed for the life of a store, so a new
certificate arrives with a store that has no saved publication.
A node refuses the package of a device its current profile no longer lists. An invite
that finds no package keeps the draft and tells the person to try again later.

The current fetch API has no non-consuming stock count, so the client cannot know when
ordinary stock is low. The last-resort package keeps new invitations possible after
the four ordinary packages are consumed; one-time stock is not refilled. Reusing one KeyPackage increases exposure if its private material is
compromised and means multiple Welcomes can target the same key. OpenMLS explicitly marks
and supports this mode. A fixed batch on every profile save or foreground start would hit
the 20-package quota and grow private state, which is why the batch goes out once. A stale device certificate requires a refreshed verified profile
before an invite is retried.

| Refill option | Benefit | Cost or limit |
|---|---|---|
| One rotating last-resort package (chosen) | Uses the existing wire format, node replication and OpenMLS reuse; works after ordinary stock is consumed. | One private key can serve multiple Welcomes until rotation or expiry; it needs a durable revision and retry record. |
| Owner-authenticated stock inventory | Can top up ordinary packages to a low-water mark. | Adds a wire request, authorization and per-replica stock reconciliation; a count can change as peers consume packages. |
| Blind ordinary batch on every resume | No new wire request. | Can hit the 20-package quota and accumulate unused sealed keys without knowing whether nodes received stock. |

## Implementation checkpoints

1. Confirm the storage ADR and implement profile-bound open, the initial schema and failure tests.
2. Persist MLS state, inbox deduplication and exact outbound bytes in one transaction; test
   crashes immediately before and after commit, send and ack.
3. Add per-profile settings and pass history with restart/default tests. Add interaction events,
   the persisted interaction HLC and view-day deduplication (done).
4. Wire platform paths, permissions, backup exclusions and profile switching, then verify Linux
   and Android first; other platforms follow before release.

SQLite was chosen because the node already uses `rusqlite`, transactions cover the MLS/queue
boundary, and the client needs indexed history with room for future released-schema migrations. Independent JSON files would avoid
a client SQLite dependency but make atomic state-plus-outbox updates and crash recovery harder.
Encrypting the whole database would add a key lifecycle and recovery dependency; the current
threat decision instead relies on platform protection and desktop disk encryption. The identity
and MLS sealing keys remain protected separately either way.
