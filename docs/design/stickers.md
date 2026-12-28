# Sticker packs

Status: required for v0.0.1. The bounded in-memory TAR reader exists in
`rust/client/src/sticker_tar.rs`. `sticker_webp::check_header` bounds the RIFF envelope,
canvas, embedded frame dimensions, animation count and duration, and rejects EXIF/XMP.
The header check alone neither validates compressed pixels nor makes input safe to
render. `sticker_webp::decode::first_frame` runs it before image-webp 0.2.5, rechecks
decoder dimensions/frame count/duration/output size, applies a 16 MiB decoder budget,
catches decoder panics, rejects a fully transparent first canvas and returns RGBA8.
It decodes only the first frame; later compressed frames are not decoded for playback.
Some library allocations ignore the budget, so this is not process isolation.
The shared decoder keeps validation consistent across platforms and avoids
additional OS decoder paths for peer bytes. Validate the RIFF container, canvas
and all frames before constructing the decoder. Recheck dimensions, frame count,
duration and output size. The decoder uses a 16 MiB memory limit and returns
bounded first-frame RGBA. Reject fully transparent output and contain unwinding
panics. Some allocations bypass the decoder limit, so header checks, fuzzing and
CI measurements of CPU, binary growth and representative animated files remain
required. Allocator aborts and hangs are outside the protection of panic handling.

`sticker_manifest::check_files` structurally checks a decoded
manifest against exact root files: safe unique names, count/byte bounds, SHA-256,
original manifest identity and manifest-order output. Its aggregate plaintext bound
is necessary but not sufficient for the 6 MiB sealed-record limit; protobuf and
sealing overhead still need checking. It does not parse JSON, check display text or
validate WebP pixels, and cannot authorize storage/rendering. The typed
`sticker_manifest::json::parse` stage checks format, duplicate known fields, clean NFC
names and one-grapheme labels (both at most 64 code points), hashes and bounded entry
count. Parsed entries stay bound to the original bytes when invoking file checks;
unknown formats ask to update. Unknown JSON fields are ignored for extensions.
The shared Rust core uses typed serde JSON decoding and Unicode grapheme
segmentation. Per-platform parsers could disagree at the trust boundary.
Maintained parsers avoid replicating JSON and grapheme rules by hand. Apply
file membership and hash checks to the parsed entries, and derive pack identity
from the original manifest bytes. WebP decoding has a separate validation path.
`sticker_pack::import_tar` and `from_peer` build immutable protobuf pack records
through the shared JSON/file/hash/first-frame validator. Original manifest bytes
are field 1; field 2 repeats files in manifest order. Peer field lengths/counts are
scanned before allocation. The full encoded record plus chunked AES-GCM tags must
fit 6 MiB. RGBA is checked one frame at a time and discarded during pack validation.
Pack storage, the composer's collection manager and tag-14 receive are implemented;
Session supports saved-pack upload reuse, metadata sends, guarded pack-control receive and
bounded request/answer workers. Desktop has picker/send, image and Add-pack controls. Scheduled
fuzz run 45385347498 passed `fuzz - sticker_webp` and retained its corpus/crash artifact.
The `release-sizes` workflow measures first-frame decoding on deterministic 512×512 images.
The `sticker-webp-metrics` artifact contains raw samples, inputs and toolchain details. In
[run 47856306109](https://github.com/abbat/dyapp/actions/runs/47856306109), on Linux x86-64 at
`69239a282`, each sample ran 100 decodes. These are medians across three samples.

| Fixture | Input | CPU per decode | Wall time per decode | Process peak RSS |
|---------|------:|---------------:|---------------------:|-----------------:|
| Static | 660 B | 0.130 ms | 0.126 ms | 15.1 MiB |
| Animated, 30 frames over 3 s | 24,300 B | 0.199 ms | 0.184 ms | 15.1 MiB |

Peak RSS includes process and allocator high-water state. The decoder only produces the first
frame, so playback would require separate measurements.
Windows final-client CI measured 33,354,240 bytes at 71b8db6f (run 42027448931) before the
decoder and 34,326,016 bytes at 36eb6369 (run 42366936875) after it. The 971,776-byte
(2.9135%) range includes unrelated intervening changes and is an upper bound, not isolated
decoder cost; the existing 5% final-artifact budget remains the regression gate.
The WebP fuzz target uses static, animated and corrupt seeds. Its 256 KiB input cap
covers the allowed compressed-byte range.
The reader caps the archive envelope at 8 MiB (including TAR padding), files at
121 including the 64 KiB manifest, and sticker file bytes at 256 KiB. The separate
6 MiB sealed-pack limit is enforced by pack validation. GNU tar fixture bytes
exercise archive parsing only; the fixture sticker payload is deliberately not WebP.
The scheduled sticker_tar fuzz target mutates this archive seed and checks accepted
file-count, path and byte bounds; its CI execution is still required before release.

A user imports a sticker pack from a file, sends stickers from it in a chat, and a peer can save
the whole pack and send from it too. Every sticker travels as an ordinary sealed
[attachment](../architecture/messaging.md) through the nodes. The transport does not change.

## Decisions

| Decision | Choice | Why |
|----------|--------|-----|
| Source | Import only; the format has room for built-in packs, v0.0.1 ships none | All content is untrusted, so one validator covers every path |
| Import file | Uncompressed TAR with `manifest.json` at its root | Authors have `tar`; no new dependency; no decompression bombs |
| Peer exchange | Protobuf record rebuilt from the manifest and files | Peer input never reaches the TAR parser, TAR metadata stays on the importer |
| Delivery | Single sticker and whole pack as separate attachments | A recipient downloads only what they see, a pack only on a tap |
| Image format | Static or animated WebP, decoded in the Rust core | One decoder, RGBA to every UI, OS image decoders never see peer bytes |
| Animation | v0.0.1 shows the first frame on every client | Playback costs about 92 MiB and 160 MiB/s of IPC per sticker at the limits below |
| Rights | No confirmation, setting or per-pack block | The author decides what they send; the existing peer block is the protection |
| Identity | Pack ID is the SHA-256 of the manifest bytes; a pack is immutable | A new version is a new pack |

Automatic pack redistribution is an accepted risk: a person may spread a pack they have no rights
to. A legal review is not a release condition.

### Alternatives rejected

- **Peer-to-peer transfer from whoever is online.** There is no client-to-client channel and
  [clients never publish addresses](../architecture/messaging.md); it would add a new transport.
- **Direct download links.** A sender could point every recipient at a host of their choice, which
  turns a chat into a traffic source against that host and reveals recipients' IP addresses to it.
- **ZIP.** It needs a new dependency and a defence against compression bombs. WebP is already
  compressed, so ZIP saves nothing.
- **Telegram files as they are.** TGS and WebM would need two more decoders. Authors convert
  before import.
- **Pack only, or a sticker only by hash.** Pack-only makes the first sticker cost megabytes;
  hash-only leaves a peer with an empty message until they ask for something.

## Pack format

```sh
tar -cf cats.tar manifest.json *.webp
COPYFILE_DISABLE=1 tar -cf cats.tar manifest.json *.webp   # macOS
```

```json
{"format":1,"name":"Cats","stickers":[{"file":"cat.webp","sha256":"...","emoji":"😺"}]}
```

An unknown `format` fails with "update the app". The `name` and `emoji` are untrusted: they follow
the display-safety rules of profile text ([profile text rules](../architecture/protobuf-schema.md#profile-text-rules)
and `check_name`), the name is bounded and `emoji` is one grapheme.

The reader lives in the core and accepts only regular files at the archive root. Links, folders,
files the manifest does not list, and any other entry, including macOS `._*`, fail with an error
naming the file. PAX metadata records are skipped.

### Limits

| Limit | Value |
|-------|-------|
| One sticker | at most 256 KiB, longest side at most 512 px |
| Animation | at most 90 frames and 3 s |
| Pack | sealed size at most the node media limit of 6 MiB |
| Stickers in a pack | at most 120, also subject to the 6 MiB sealed-pack limit |
| Manifest | at most 64 KiB |
| First frame | not fully transparent |
| Metadata | EXIF and XMP refused |
| Saved packs on a device | 300 MiB; over it import or save fails with an error, nothing is evicted |
| Individual chat stickers | Same storage settings and cleanup as other chat media; no separate sticker quota |
| Single sticker uploads | 16 MiB in charged units per sender |

The entry limit bounds manifest validation even for tiny files. The manifest boundary test
accepts 120 entries and rejects 121. A pack over 6 MiB reports the overflow so its author can
split it. The standalone upload budget fits 12 distinct maximum-size stickers at 1,311,040
charged units each while their reservations are live. Smaller uploads can fit more. The upload
ledger tests check that exhausting this budget leaves sealed pack uploads available.

## Validation

One validator runs before anything is stored, for an import, a pack from a peer and a single
sticker. It checks the hashes against the manifest, the size and WebP parameters, reading the
header before any frame buffer is allocated. Decoding runs in the background under `catch_unwind`.
Only RGBA leaves the core. `image-webp` becomes a new direct dependency; its memory limit does not
cover every allocation, so a hang or a large allocation stays a residual risk and the header check
carries the load.

The TAR reader and the pack validator get fuzz targets and corrupt fixtures. A GNU tar archive is a
checked-in fixture; on macOS and Windows a desktop test packs the files with the system bsdtar and
imports the result.

## Wire

Three MLS application variants use the next free outer tags; nodes see only sealed blobs.
Tag 14 sticker decoding and authenticated session receive are implemented. Pack controls
15/16 now route through durable per-chat authorization on receive. Their
`chat::pack_control` payload codecs bound input to 2 KiB before protobuf allocation,
require 32-byte manifest IDs and reuse the shared attachment codec. An answer has no preview
or release capability, zero nested message ID/HLC and at most 6 MiB including GCM tags.
A valid descriptor alone never authorizes a download. Tag 13 stays private own-device `PeerChange`.

| Tag | Body |
|-----|------|
| 14 sticker | 16-byte logical ID, HLC, pack ID, sticker SHA-256, emoji, pack name, optional attachment descriptor |
| 15 pack request | pack ID |
| 16 pack answer | pack ID, attachment descriptor |

The tag-14 payload leaves room for an optional thumbnail. No client release exists yet, so no older client
needs a stub.

The existing tag-6 descriptor conversion and validation live in
`rust/client/src/chat/attachment_wire.rs`, shared within the chat codec. Sticker-body
integration uses this same validation boundary.
`chat::sticker::Sticker` now encodes/decodes a payload bounded at 2 KiB before protobuf
allocation. It uses the manifest's clean NFC name and single-grapheme label rules,
fixed-size IDs, a signed-range HLC and an optional existing attachment descriptor.
The nested descriptor's message ID/HLC must equal the sticker's; its release secret
is zero, preview is empty and plaintext size is 1..=256 KiB. A mismatched plaintext
hash preserves fallback metadata but `download()` returns no descriptor. Compressed
bytes go through `Sticker::first_frame`: it bounds the input, binds its SHA-256 to
the message and returns only validated RGBA8 through the shared WebP decoder. It also
accepts matching bytes already available from a saved pack when the descriptor is absent
or has a different hash; that descriptor still cannot authorize fetching. Outer tag 14
uses this validator before admission. Session receive applies attachment conversation guards
and commits sticker metadata, HLC, inbox/ACK and the MLS snapshot in one transaction.
Pre-match media is acknowledged without projection; forwarded stickers are refused.
Body serialization is permissive like other bodies; encryption validates by decoding first.
Session sticker sends now commit fresh ID/HLC, common-media delivery state, exact outbox
writes and MLS snapshot atomically. Its template ID/HLC are ignored; malformed labels or
descriptors fail before encryption. Sending requires an open, unblocked pair conversation.
Own stickers support terminal Delete through the normal operation path, never Edit.
Saved-pack upload/reuse and guarded pack request/answer authorization are implemented. The common SQLite media table
has a checked kind discriminator and shared insertion checks. The Store writes and reads
sticker payloads with optional descriptors, checks verified context and cross-kind ID conflicts,
and preserves unread state on replay/restart. Clear chat removes their rows and prevents replay
from restoring them. Common originals references include only hash-matching descriptors, so
no sticker-only cache is needed. Photo queries exclude sticker rows; merged history includes typed stickers. Desktop/UniFFI metadata omit transport secrets;
Desktop and Android expose a localized emoji/name fallback without edit/forward actions and
render bounded first-frame pixels. Android uses typed native on-tap/unavailable results and
retains explicit image retry after failures; its Add-pack controls remain planned.
Desktop and Android chat-list previews use newest-sticker metadata and shared unread projection;
iOS list presentation remains separate platform work. At the Store boundary, tag-9 deletion of a
stored sticker now removes its media row and leaves the shared terminal placeholder. Replays
cannot restore it; an original arriving after deletion binds its digest/HLC and releases pending
operation slots without restoring content. Edits to a stored sticker fail; early edits are discarded
when the original is identified as a sticker.

Each descriptor sent to peers carries a zeroed `release_secret`. One blob serves many chats, so a
recipient must not be able to release it for the others; the sender keeps the real secret. The
codec already takes any 32 bytes there.

The pack blob holds a protobuf record of the manifest bytes and the files in manifest order.

## Flows

### Send

The first send of a sticker uploads it as its own attachment and waits for the upload, as a photo
does. The descriptor is stored and reused for every later send, in any chat, and the blob is
uploaded again when under a day of the 168 h retention is left. Node quota charges small blobs five
times in its internal accounting units; a 256 KiB sticker including GCM tags costs 1,311,040
units. The node scales its owner quota by the same factor. The separate application cap is
16 MiB in charged units. Past that cap a sticker goes without a descriptor and the peer sees
the fallback. The Store ledger implements atomic reservation, restart-safe reuse and final-day
refresh: confirmed descriptors last seven days, uncertain uploads reserve eight days. Each
refresh has a random reservation token so a late completion cannot confirm its successor.
The same ledger now supports whole-pack records under a separate kind, with a 6 MiB sealed
bound and node owner quota. The 16 MiB application cap applies only to individual stickers.
Kinds have distinct keys and completion checks even for equal plaintext hashes; pack descriptors
have zero shape/preview and application/octet-stream. Descriptor APIs validate metadata only;
callers must first load a validated immutable Pack and bind reconstructed ciphertext to its bytes.
Every pending retry renews the uncertainty window before network I/O; repeated completion
cannot extend confirmed retention. Tests cover late retry, corrupt rows and simultaneous
reservations for the last quota slot. Expired ledger metadata can be pruned; saved packs
and chat history are untouched.
`Session::send_pack_sticker_to` now connects this ledger to the shared photo attach/put
transport. It checks owner and conversation before reserving, reconstructs only hash-matching
ciphertext and strips the release secret before staging. A failed upload retains its reservation
without adding a chat message. Confirmed reuse and quota fallback still use fresh message IDs.
After metadata staging, a transient mailbox failure returns that ID because the exact outbox is
already durable; delivery state shows the queued retry. Callers must not create a duplicate send.
Desktop `send_saved_sticker` now checks the viewed identity and selected saved pack/index,
then uses the same session gate, open-profile/network path and error codes as photos. It returns
the queued message ID after durable staging. The desktop picker invokes this command; exact-head
native/live-node acceptance remains a CI obligation.
Common UniFFI `ChatSession.submit_saved_sticker` loads the owner-authenticated saved pack
and delegates to `Session::submit_pack_sticker_to`, returning typed `Accepted`/`Queued`
with the committed logical ID. Selection refusals stage no chat message; an upload refusal
can retain its core reservation. Common `saved_sticker_packs` exposes core-bounded metadata
pages and exclusive cursors, with actual encrypted-byte accounting and unreadable entry states.
It preserves invalid files and never returns compressed media or trusted labels for unreadable
entries. Common `saved_sticker_frame` returns one authenticated entry as bounded core-decoded
RGBA8 with its actual dimensions, manifest index, emoji and content hash. Mobile OS decoders
never receive its compressed WebP bytes. Common `import_sticker_pack` uses the same core
validator and sealed store as desktop and reports validated PackID plus new/already-readable
success. `sticker_import_byte_limit` exports the parser's picked-file bound. Desktop collection
pages project the same bound as `maxArchiveBytes`; import stays disabled until that opening has
valid metadata, then checks file size before reading and actual bytes before native submission.
Storage failure
can occur after file publication; refresh the collection before deciding what to retry.
Common native mailbox processing runs the existing bounded core answer/download jobs after
mail application, under the same identity/session ownership. Only admitted explicit save intents
can download packs; completed saves contribute to the refresh count and controls remain hidden.
Shared `sticker_requests::status` owns received-pack state and saved-file/request reconciliation;
desktop only projects typed outcomes. It authenticates the clicked hash before accepting saved
status, preserves generation/deadline/failure and never deletes unreadable saved content.
Common `ChatSession.chat_sticker_pack_status` exposes only the core-computed phase/failure,
current generation and retry deadline, without networking or peer capabilities. Shared
`sticker_requests::prepare` applies exact-generation Retry/StopWaiting without MLS; Request/Fresh
return an owner-bound staging plan only after local publication admission. The plan revalidates
selection and device listing against the admitted session, then queues the core MLS/outbox
transaction without networking. Desktop delegates to this path. StopWaiting retires acceptance
without recalling queued packets. Common `ChatSession.change_sticker_pack_request` projects typed
Request/Retry/Fresh/StopWaiting actions into this path under the native session lease, without
opening a second MLS session. Retry preserves the answer but rotates its generation. Its successful
attempt contains either current status or an explicit unavailable projection; a later read failure
never becomes an application failure or permission to blindly resubmit. Success is local application
or no-op, not delivery. Android has a non-UI real-node instrumentation scenario for native
import/send, explicit pack save, authenticated collection/frame, bounded picker page, resend and
recent-choice readback with hidden controls.
The ordinary Android instrumentation suite runs this scenario through JNI against its real node,
including privacy checks for older unread text. It verifies the backend path; mobile action UI,
reboot/upgrade and idle-policy acceptance remain separate work.

Common `MobileIdentityOperation.remove_saved_sticker_pack` removes only an explicitly confirmed
PackID through core storage. It needs identity admission but no chat/media sealing key, matching
desktop recovery of unreadable packs. Missing is false; post-unlink failures require authoritative
refresh and never imply rollback. Other packs, chat history and outbox remain untouched.
Android Settings → Photos wires the common collection/import/removal APIs through the owner-bound
saved-pack dialog and bounded OS file picker. Received chat sticker rows render the common pack
controls with exact message selection and generation; Manage opens that same dialog. Mailbox refreshes
and manager closure reread the local pack status; success still means local staging, not delivery.
Kotlin does not calculate retry eligibility or deadlines. Android also wires the composer picker to
native saved/recent pages and standalone typed submission. iOS collection/picker wiring remains planned.

Shared `sticker_picker::page` and `thumbnail` own manifest-order eight-entry pages and
proportional RGBA resizing within a 96px bounding box through the bounded core decoder. Wide and
tall images keep their aspect ratio (128×64 becomes 96×48; 64×128 becomes 48×96), with no square
stretching. Desktop maps these results to its existing
JSON without media calculations. Shared `sticker_picker::recents::page` resolves exact hash-plus-emoji
choices against saved packs, caches at most one pack, filters missing/invalid content without deleting
files and preserves original-list cursor offsets. Transition cancellation or storage/decode failure
returns no partial page. Desktop only projects its unchanged flattened JSON. Common
`ChatSession.saved_sticker_page` and `recent_sticker_page` project these core pages under the
existing session/identity lifetime, with checked 32-bit offsets and safe labels/selectors/RGBA only.
They perform no networking or state mutation. Android has an owner-bound adapter and presentation
model that retain exact shown choices, native cursors and local Back history. A committed typed send
blocks repeat admission; retiring the picker drops late display results without interrupting native
work or changing the text draft. Its composer dialog shows native pack/recent choices, proportional
thumbnails, Back/Next and explicit refresh. Manage returns to a fresh opening after the shared manager
closes. A feed-refresh failure cannot turn an already committed send into a retry. Full saved-frame
and collection exports are separate APIs.

Common `sticker_requests::Status::controls` supplies the ordered Request/Retry/Fresh/StopWaiting/
Refresh/Manage display choices, independent of client clocks. Native status includes this typed
list; actual mutations still recheck full selection, stored generation and authorization. Tauri
renders the projected controls directly and refuses callbacks from replaced buttons. A failed
read retains the last known caption and offers only read/management recovery. Android received
sticker rows consume this projection directly through the shared native status/actions.

Shared `sticker_media` owns current full-key selection, identity/content revalidation,
authenticated local-source lookup, automatic-download admission and decoded completion/cache
retention. Desktop and common native `ChatSession.chat_sticker_frame` delegate these rules
to core. Native results contain actual dimensions and RGBA8 only; full stored message identity
is required and an explicit tap supplies manual download permission. Core `Snapshot::access`
checks local pixels before descriptor availability and automatic-download eligibility. The native
`chat_sticker_image` API returns typed ready/on-tap/unavailable outcomes, including origin NotFound;
transport and validation failures remain errors. The older frame API keeps its error-code contract.
OS network reports, connection transport and display projection stay in adapters. Android chat
rendering consumes typed results off UI, converts straight-alpha RGBA through Android color APIs,
and drops cancelled presentation results. Compressed WebP and retrieval descriptors stay in Rust.

### Receive

The client looks the hash up in its packs and cache. If absent, it fetches under the
`attachment::auto_download` rules, checks that the descriptor's plaintext hash equals the sticker
hash, validates and caches. A mismatch or a failure shows the fallback: emoji, pack name and an "Add
pack" button. The fallback also covers an expired blob, auto-download off and a sender over budget.

### Save a pack

The shared Store now saves validated packs as sealed identity-local files, with bounded
reads, idempotent saves and a 300 MiB quota without eviction. Wrong-key and corrupt files
are preserved. Desktop protects the sealing secret even before the first MLS session.
The Store also lists validated names, sticker counts and encrypted sizes in PackID-ordered
pages of 32, reporting unreadable entries and unrecognized-file counts without deleting them.
Linux/Windows expose local import and paged-list commands. Both require the caller's viewed
identity, retain its lease through blocking work, and use the identity's sealing secret.
Import validates the bounded TAR before creating local state. The composer's manager offers TAR import,
a paged collection list, retry and text-only error details in English and Russian. Files above
8 MiB are refused before browser reading. Each opening owns its callbacks; closing or changing
identity discards pending display updates and prevents imports whose file read has not finished.
The core supports explicit removal of a selected saved PackID, including corrupt content,
without pruning other packs or interrupted files. Removal frees the counted file bytes and is
serialized with saving; it does not erase other copies. Desktop offers a per-row Remove action
with native confirmation, Cancel/Escape and a full PackID. Old dialogs and completions cannot
change another view or identity. Picker and request controls use these identity-scoped commands.
Android treats a false removal result as `operationFailed` and does not repeat the unlink; best-effort
history refreshes remain distinct from committed native operations.

"Add pack" sends tag 15 into the same chat. The request waits in the mailbox if the sender is
offline, so no peer has to be online. The device that sent a sticker from the pack into this chat
will answer with tag 16, at most once per peer and pack per day, reusing one pack blob. Requests for a
pack never sent into this chat are ignored, so a peer cannot probe what someone holds.
The Store now records per-peer/PackID sharing proof atomically with an own sticker. An incoming
sticker grants no permission. The proof survives local Clear/Delete and canonical group changes:
the peer already saw that pack ID. It is historical evidence only; response handling must also
check an open, unblocked chat and that the pack is still saved. The Store now queues authorized
response jobs with MLS/inbox/ACK, at most one generation per peer/PackID and 64 pending jobs
per identity. Due reads return at most 32 jobs. Failures use the outbox's 1 s exponential
backoff capped at 1 h; duplicate requests cannot reset it. Stored daily cooldown is checked
before queueing. Response completion now commits its exact outbox and the rolling 24 h
cooldown together, requiring the current job token, an open/unblocked shared pair and a
regular saved-pack file. Saved-file presence is rechecked under the same writer lock as
pack removal. Old workers cannot finish a newer job; missing packs can retire work without
advancing cooldown. Session receive routes controls through these guards. Allowed-chat controls
receive common receipts uniformly, including unsolicited/duplicate controls, then are consumed
before history/UI. Blocked and pre-match controls create no work. Generic Session sends refuse
control variants. Dedicated staging derives requests from a selected received MessageKey and
responses from a current job; Store projection, sealed MLS and exact writes commit together.
Failed local commits invalidate advanced in-memory MLS, so reopening restores the old snapshot.
Send wrappers deliver only after commit. `respond_sticker_pack_requests` now processes at
most four due jobs per call, honoring a stop callback between jobs and after upload. It checks
owner, partner/open/block/sharing state, loads a validated saved pack, reuses the typed ledger
and photo attach/put transport, and strips release capability before staging the answer.
Missing/invalid packs retire work without deleting files; transient reads/uploads keep a
scheduled retry. Reuse also verifies immutable plaintext and ciphertext binding. Corrupt ready
keys cannot stage a response or a new sticker history row. Tests cover wrong owner, stop/block,
removed packs and five due jobs leaving one for the next batch. Failed local
staging reopens committed MLS before further work. After successful staging, mailbox failures
belong to the common outbox. Desktop polling runs the bounded workers; receiver processing is described below.

The Store now stages up to 64 outstanding peer/PackID requests with MLS and exact outbox
writes atomically. Each request is derived from an existing received sticker in an open,
unblocked pair; it retains the selected hash and generation across restart and retry. A stale
save completion cannot retire a new request. Tests cover changed block/open state, wrong or
cleared selections, quota exhaustion, retry at capacity and simultaneous last-slot requests.
The Store now admits one canonical answer only into the matching pending peer/PackID row,
with MLS snapshot, inbox digest and ACK in one commit. Unsolicited, cross-peer, blocked and
closed-chat answers are ACKed without retaining a descriptor. Replays and competing answers
cannot replace the first descriptor; reads require the active request token. Corrupt stored
answers fail closed. Admitted answers now have durable download failure codes (fetch, invalid,
quota or storage) and the same 1 s..1 h backoff. Due reads expose at most 32 metadata-only jobs;
duplicate answers cannot reset the deadline. Explicit download retry keeps the descriptor and
clicked hash but rotates the token, so old callbacks cannot complete or defer the new attempt.
Waiting requests, failures and retries survive restart. Requested-pack saving rechecks token,
clicked hash, PackID and open/unblocked pair under the same writer lock as quota/publication.
The pending row retires in that commit, even when the validated file already exists. If rename
succeeds but the SQLite commit fails, intent remains and retry finishes against the existing
file; nothing is evicted. The core download worker now processes at most four due admitted
answers, reusing a validated local file when available. Otherwise it fetches through the photo
attachment path, validates the complete pack and clicked hash, and uses guarded publication.
Stop checks surround work and successful fetches; an in-flight transport retains its own deadline.
Blocked/closed pairs retire only current intent. Missing joined groups and fetch/validation/quota/
storage failures keep typed scheduled retries. Tests reject malformed/wrong-ID packs, missing
clicked hashes, unsolicited/stale completions and a block during fetch. A stop after transport
leaves intent unchanged; unreadable local files retain retryable storage status. Five admitted
local recoveries leave one for the next pass. Explicit fresh-answer staging now rotates the token,
clears the previous descriptor/failure and commits new tag-15 writes with MLS atomically. It keeps
the originally clicked hash for active intent, including low-level single-group cleanup;
failure retains the old answer. Full Clear chat cancels that peer's pending requests in the same
transaction as history and unsent writes. Saved packs, recents and historical sharing proof stay;
accepted mailbox packets cannot be recalled. Late answers cannot restart cancelled intent, and
old fetch callbacks cannot publish or retire a newer request.
Old callbacks cannot change the new attempt. Ordinary download retry retains its useful descriptor.
Already queued requests and the sender's daily answer limit remain in effect. Desktop mailbox
passes now run both bounded workers on the configured node under the identity/session lease.
Completed saves contribute only to the local refresh count; controls remain absent from history
and unread notifications. Desktop `chat_sticker_pack_status`
exposes only saved/new/waiting/downloading/failed state, a local generation token, typed failure
and retry deadline. Saved status requires the clicked hash in the authenticated pack. A locally
imported pack can retire matching waiting intent through guarded saving even before an answer
arrives; its original clicked hash must also belong to the pack. A claimed unrelated hash is
reported as `stickerMissing`, never Added. Tokens identify attempts and carry no media capability.
`change_sticker_pack_request` stages Request/Fresh locally before any connection attempt; the
common mailbox pass delivers them, so offline actions remain queued. Repeated initial Request
is idempotent. Retry/Fresh/StopWaiting require the observed token; Retry keeps the descriptor,
Fresh stages a new answer request, and StopWaiting retires only local acceptance. It cannot
recall already queued packets. Retry/stop do not advance MLS. The desktop now reads status for
visible received stickers in open chats. Add pack stages locally, then starts the existing mailbox
pass without waiting for its network result. Waiting/downloading/failure states expose Stop waiting;
Retry keeps an answer, and invalid answers can explicitly request a fresh copy. Quota/storage
recovery opens the collection manager. A storage failure without a generation offers Refresh and
Manage, not Retry; a missing clicked sticker never offers Retry or Fresh. Unrelated claimed hashes
cannot be requested again from that message. Action errors read back status before enabling recovery; a generation conflict never
retries itself. Closing the chat leaves intent queued, while full Clear chat cancels it.

The recipient accepts an answer only for a request it has pending in this chat. The pack must hash
to the requested ID and contain the sticker that was tapped. It is sealed into the identity's folder
like `originals/` and kept until the user deletes it. A saved pack equals an imported one: its owner
sends from it on their own quota and answers requests in chats they sent it into.

A pre-match chat follows the attachment rules in
[likes, matches and chats](chats-and-matches.md): a non-match's sticker is dropped before a reply,
and tags 14 and 15 from a non-match are refused.

## UI

Desktop `saved_sticker_page` now exposes a validated saved pack in pages of at most eight
entries. Each entry carries only its index, emoji and an RGBA thumbnail resized to at most
96 px with the existing image library. The response also carries clean pack name/ID, total and
next offset; it contains no WebP, attachment key or capability. `send_saved_sticker` accepts
only peer/pack/index plus the viewed identity, loads the validated saved pack and sends through
the common session gate/outbox. Core `recent_stickers` now returns at most 20 device-local
PackID/hash/emoji choices. A new local send updates their HLC order in the same history/MLS/outbox
transaction; receive, replay and failed staging do not change recents. The clean emoji distinguishes
valid entries sharing identical pixels; native lookup must match hash and emoji. Pack names and
capabilities are not stored there. Desktop `recent_sticker_page` resolves exact hash/emoji choices
against authenticated saved packs, returning at most eight 96 px thumbnails per page. Missing or
invalid packs and unavailable entries are skipped without deleting files; storage errors remain
retryable errors. It scans at most 20 recent records and retains one full pack at a time. The cursor
indexes the original recent metadata, and identity transitions abort the response. The desktop
composer now opens a canvas picker with recents, saved-pack choices, eight thumbnails per page
and Previous/Next. Pack choices also page at 32 records. Cancel/Escape returns to the composer;
Manage packs opens the existing import/removal dialog and returns to the picker. Sending queues
a standalone sticker through the common outbox and preserves the text draft. Per-opening/read
and identity guards prevent stale replies from repainting another view. Received-message pack
controls distinguish new, saved, pending and typed failures; they never expose a media capability.

- The desktop composer has a sticker button, pack choices and 20 local recents. The empty state
  links to Manage packs, whose Import TAR action uses the existing file picker.
- A sticker is sent alone, with no caption and no bubble, at most 192 pt.
- Delete works through tag 9. The desktop delete command now accepts live own stickers only
  with the exact peer/group/message selection; edit remains restricted to text. Own stickers
  expose Delete under the same open-chat action policy as text; Edit and Forward remain hidden
  and are refused by the codec. Android uses the same shared preflight through explicit-author
  native deletion, a Delete-only long-press menu and a per-opening confirmation. Retired callbacks
  cannot delete through another identity; typed commitment blocks repeat admission.
- The desktop chat list shows emoji and pack fallback. Shared core notification Text content shows
  emoji plus localized Sticker for the latest unread sticker; a read media marker still suppresses
  older retained text. Generic/name-only, muted/blocked and non-open-chat rules stay unchanged.
  Desktop delegates to this policy without media/pack lookup; OS posting stays platform-specific.
  Common native `receive_with_notice` applies this policy during mail work; Android `MailJob` consumes
  only the admitted sender/plain body and `MailNotice` retains OS/public-lock-screen presentation.
  Actual background-device notification execution remains release acceptance work.
- The accessibility label is "Sticker: 😺, pack Cats".
- Manage packs in the composer picker lists packs with their size, import and confirmed removal.
  Photos settings control the shared individual-media cache; saved packs have a separate fixed quota.
- Errors name the file and the reason. Imported filenames are quoted with escaped
  formatting/control characters so hostile text cannot reorder an error message.

## Lifecycle

- Packs, cache and recents belong to one device and are not synced between linked devices.
- They live in the identity's folder and go with it.
- Individual stickers follow the common [chat-media storage policy](client-local-storage.md),
  including auto-download, the shared off/256 MiB/1 GiB originals setting, LRU and cleanup of
  unreferenced media when history is cleared. They have no separate 50 MiB cache or sticker-only
  retention policy. Core reference tracking and sealed-file storage now share the photo path:
  restart, shared LRU/off settings and last-reference cleanup are covered with real files and
  validated first-frame pixels. Saved packs survive these operations. Desktop now exposes
  `chat_sticker_frame`, bound to viewed identity and current peer/group/author/message. It checks
  kept bytes, then a validated saved pack, and fetches only under the photo automatic policy or
  an explicit tap. Selection and transition guards run around I/O; retention uses the common cache.
  Its binary response is little-endian u32 width and height followed by RGBA8, at most 512×512;
  peer WebP and capabilities never reach the WebView. The desktop draws these pixels on a canvas,
  at most 192 pt, without a bubble. IntersectionObserver starts visible automatic reads under the
  shared native media policy. Load sticker explicitly retries with manual permission; emoji/name
  fallback remains on policy denial, missing media, malformed frames or transport failure.
  Per-view/identity guards reject old replies after switching or clearing the conversation.
  Unchanged same-chat mailbox refreshes preserve mounted rows and their message objects, so
  an in-flight image can finish without a second native read. Changed render inputs invalidate
  old replies; there is no additional retained-pixel or persistent sticker cache.
- Deleting a pack leaves independently retained chat-media copies available under that policy;
  otherwise history shows the fallback. A deleted pack is no longer answered for.
- Local cleanup has the same [best-effort deletion](../decisions/0011-best-effort-deletion.md)
  limits as other chat media.

## Accepted leaks

Nodes see the same blob fetched by many readers and can correlate them. Reusing one blob saves
quota and traffic at that cost. Content stays sealed. A recipient can reshare a sticker's descriptor,
as they could any file they received.

## Desktop integration evidence

Linux CI's existing two-client loopback scenario now imports a real TAR through File/change,
sends from the saved picker, preserves metadata fallback when an isolated expired blob is
unavailable or its read hits a retryable transport failure,
requests the pack while its owner process is stopped, then receives the answer and replies from
the saved pack across relaunches. The fixture advances node attachment deadlines and quarantines
generated blob files rather than waiting for maintenance; it does not change MLS packets or app
clocks. Native execution and final release-size measurements remain CI acceptance, and local
mocked WebKit checks do not replace them. Other platforms retain their own end-to-end acceptance.

## Release verification

The Android and iOS native chat suites exercise an uploaded sticker's expiry, a delayed response
from the pack owner, saving the pack and resending a sticker. See the
[native fixture contract](../testing/ui-testing.md) for what each suite observes.

The latest recorded passing size checks below describe their named release artifacts. Each JSON
size report identifies its source revision and baseline.

| Artifact | Size | Growth against baseline | CI |
|----------|-----:|------------------------:|----|
| Linux x86-64 Release executable | 62,871,768 B | +3.52% | [reproducible 48198574442](https://github.com/abbat/dyapp/actions/runs/48198574442) |
| Windows x86-64 unsigned Release EXE | 22,864,384 B | −42.94% | [release-sizes 48193688538](https://github.com/abbat/dyapp/actions/runs/48193688538) |
| macOS universal unsigned Release ZIP | 33,983,101 B | +3.18% | [release-sizes 48193688538](https://github.com/abbat/dyapp/actions/runs/48193688538) |
| iOS arm64 unsigned Release IPA | 11,090,339 B | −10.67% | [release-sizes 48193688538](https://github.com/abbat/dyapp/actions/runs/48193688538) |
| Android unsigned Release APK | 78,688,587 B | +4.11% | [release-sizes 48193688538](https://github.com/abbat/dyapp/actions/runs/48193688538/job/147927793390) |
| Android unsigned Release AAB | 32,833,803 B | +2.43% | [release-sizes 48193688538](https://github.com/abbat/dyapp/actions/runs/48193688538/job/147927793390) |

All listed size checks passed on revision `3f4053ae6`.

The WebP fixtures measure decoder time, compressed input size and process peak RSS. On
`3f4053ae6`, the static 512 × 512 fixture (660 B) decoded in a median 0.270 ms and the
30-frame 512 × 512 fixture (24,300 B) decoded in 0.351 ms per iteration. Median process peak
RSS was 15,675,392 B for both, with no measured increase during decoding. The 16 MiB
decoder limit and shared chat-media storage limits are enforced separately. The loopback
`near_limit_sticker_pack_upload_records_the_sharded_owner_charge` test validates and seals a
near-limit pack, uploads it through the client's signed attach and put operations, and reads it
back. The node records a charge of 10,472,475 bytes for 6,283,485 bytes of ciphertext. The test
checks `ceil(ciphertext bytes × 10 / 6)` for six data and four parity shards. At the 6 MiB
ciphertext limit that formula charges 10 MiB.
