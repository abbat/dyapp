# Protobuf Schema

> **Status:** the schemas in `proto/` are compiled into the Rust crates
> ([code generation](../development/protobuf-codegen.md)). `identity.proto` and `profile.proto`
> are the signed profile used today. `node.proto` defines the libp2p node protocol; `dyappd`
> serves `/dyapp/node`, `/dyapp/profile`, `/dyapp/keypackage`, `/dyapp/mailbox`,
> `/dyapp/mailbox-push` and `/dyapp/media`
> ([bootstrap](bootstrap.md#served-protocol)).

## Files

| File | Package | Messages |
|------|---------|----------|
| `proto/identity.proto` | `dyapp.identity` | `SignedRecord` |
| `proto/profile.proto` | `dyapp.profile` | `Profile`, `ProfileCondition`, `DeviceCertificate` |
| `proto/node.proto` | `dyapp.node` | `Status`, `Role`; requests and replies of `/dyapp/node`, `/dyapp/profile`, `/dyapp/keypackage`, `/dyapp/mailbox`, `/dyapp/mailbox-push`, `/dyapp/media`, `/dyapp/search`, `/dyapp/inventory`, `/dyapp/digest` |

The files are the source; comments in them define each field.

## Sticker pack attachment records

`rust/client/src/sticker_pack.rs` defines an immutable attachment plaintext record:
bytes field 1 is the original JSON manifest and repeated bytes field 2 contains
sticker files in manifest order. The pack ID is SHA-256 of the original manifest,
not the protobuf encoding. TAR import and peer records use the same JSON, file,
hash and first-frame checks. Peer input is scanned for field counts and lengths
before protobuf allocation; duplicate manifests are rejected and unknown fields
are skipped. The encoded record plus one 16-byte AES-GCM tag per 64 KiB attachment
chunk must fit 6 MiB. The bounded validated pack exposes read-only state.
Chat sticker/request/answer variants, storage and UI integration remain planned;
outer chat tag 13 already belongs to private own-device state.

## Signed records

`SignedRecord` carries the signer's Ed25519 public key, a payload and a signature over
`domain || payload`. The domain label (for example `dyapp/profile/v1\0`) names what is signed, so
a signature for one kind cannot be replayed as another. The payload is signed and stored exactly
as received, so a node keeps fields it does not understand.

| Payload | Domain | Signed by |
|---------|--------|-----------|
| Legacy `dyapp.profile.Profile` without `previous` | `dyapp/profile/v1\0` | identity key |
| `dyapp.profile.Profile` with protected `previous` | `dyapp/profile-conditional/v1\0` | identity key |
| Search-only deleted `dyapp.profile.Profile` | `dyapp/search-withdrawal/v1\0` | identity key |
| `dyapp.profile.DeviceCertificate` | `dyapp/device-certificate/v1\0` | identity key |
| `Revoke.owner` (payload: the owner's identity key) | `dyapp/device-owner/v1\0` | device key |
| `dyapp.node.KeyPackageRecord` | `dyapp/keypackage/v1\0` | certified device key |
| `dyapp.node.Envelope` | `dyapp/envelope/v1\0` | sender key |
| `dyapp.node.Fetch`, `Ack` | `dyapp/mailbox-fetch/v1\0`, `dyapp/mailbox-ack/v1\0` | device key |
| `dyapp.node.WriteToken` | `dyapp/write-token/v1\0` | device key |
| `dyapp.node.Revoke` | `dyapp/mailbox-revoke/v1\0` | device key; identity key when it carries an `owner` binding |
| `dyapp.node.MediaKeep` | `dyapp/media-keep/v1\0` | identity key |
| `dyapp.node.MediaKeepIntent` | `dyapp/media-conditional-keep/v1\0` | identity key |
| `dyapp.node.MediaAttach` | `dyapp/media-attach/v1\0` | identity key |
| `dyapp.node.Heartbeat` | `dyapp/heartbeat/v1\0` | identity key |

## Profile

Every field is public ([ADR 0003](../decisions/0003-public-signed-profile-encrypted-private-data.md)):
anything private is end-to-end encrypted and never sent as a profile field. Empty strings, zero
categorical scales and unset optionals mean "not published"; a scale code above the known maximum
verifies and counts as not stated (see [Categorical scales](#categorical-scales)). Tag 3 is reserved after removing the unreleased
integer `age` field. Three independent optional fields publish `birth_year`
(tag 33), `birth_month` (34) and `birth_day` (35). All may be absent; a year is
needed to derive age, while month and day may be published without one. Explicit
zero or an impossible Gregorian combination is rejected. The profile core derives
possible birth-date and age bounds at an explicit UTC date ([partial birth date](#partial-birth-date));
search nodes index the bounds and apply virtual age field 1001. The client
filter helper constructs that condition for an explicit UTC date and rechecks
verified profiles. Multi-node search reports partial coverage when a node skips
it, fails or cuts a reply. `gender` and eight other searchable categories use closed `uint32`
scales on tags 36–44; the former string tags 10, 11, 13–18 and 25 are reserved.
The numeric vocabulary lives in `rust/profile/src/scales.rs`. Zodiac is
self-declared, independent of the birth date. `name` is optional public text,
which proves nothing (see [Public names and height](#public-names-and-height)). `version` orders updates (the highest validly
signed version wins, subject to a conditional record's previous-state fence); `deleted` marks a
tombstone with every other field except `pow_nonce`, `pow_bits` and protected purpose/condition metadata empty. `pow_nonce` and `pow_bits` carry the Argon2id proof of work over the signer's
key (see [Proof of work](bootstrap.md#search)); missing means 0 bits. Tag 5 held
coordinates and is reserved. `photos` link `/dyapp/media` blobs by SHA-256: each `Photo` is the
full image as ordered blobs plus one `thumbnail` blob for lists and search results: a JPEG,
long side at most 320 px, at most 24 KiB, and a client refuses a larger one without decoding it. See
the [bootstrap signed profile](bootstrap.md#signed-profile). `devices` (field 24) contains
at most 64 identity-signed, mailbox-sorted `DeviceCertificate` records; each binds a distinct
32-byte device key and MLS signature key with a positive generation. Duplicate device or MLS
keys and malformed certificates invalidate the profile. `device_owners` (field 45) holds at most
one binding per entry of `devices`: the device key's signature over the owner key, which later
closes that device's mailbox ([bootstrap](bootstrap.md#mailbox-envelope)). A binding of an unlisted
device or another owner invalidates the profile. `height` (field 46) is optional whole centimetres,
50–272 inclusive; a value outside the range invalidates the profile
(see [Public names and height](#public-names-and-height)). `about` (field 47) is plain text of at
most 500 code points that may hold line feeds; it is not indexed. `smoking`, `drinking`, `tattoos`,
`marital_status` and `pets` (fields 48–52) are closed scales, zero when not published
(see [Habits and biography](#habits-and-biography)). `seeking_genders`,
`seeking_age_from`, `seeking_age_to` and `not_looking` (fields 53–56) state who the owner is looking
for: at most 16 nonzero distinct `Gender` codes and age bounds of 18–120 that are not reversed.
`not_looking` together with any of the other three invalidates the profile
([mutual search](#mutual-search)).

### Profile text rules

Use the shared profile validator for public strings. Maintained ICU tables
supply NFC normalization and Unicode categories. A handwritten deny list
would miss characters and age as Unicode changes. Reject control, format
and private-use characters. Keep ZWNJ and ZWJ for emoji and writing systems
that need them. The biography has a separate line-feed allowance.

Enum-like strings allow 64 code points, place allows 1024, and interests
allow 32 items of up to 64 code points each. Trim Unicode whitespace, apply
Unicode lowercase and normalize to NFC through the shared interest helper.
Changing protocol limits requires compatibility review because older nodes
can reject records under looser limits.

Unassigned code points can become restricted in a future Unicode version.
Names can still resemble one another. Verification marks and safety-number
or QR comparison help establish identity.

### Mutual search

The mutual option returns profiles seeking the searcher's gender and exact adult
age. Clients offer it when both values are known. A partial birth date can yield
an exact age on some days. A result must include a sought gender and at least one
age bound. An omitted bound leaves that side unrestricted. The client clears
seeking fields when the owner selects `not_looking`, and the wire validator
rejects contradictory records. Ordinary search leaves these profiles eligible.

Nodes filter candidates in the index, and clients recheck signed results. This
design reduces unrelated results but discloses the searcher's exact age and
gender to queried nodes and binds those values to the query session.
Device-only filtering would keep those values local and require scanning more
unrelated profiles.

### Partial birth date

Separate optional components let owners disclose each part explicitly and avoid
the special syntax of partial-date strings. A year-only field would prevent
month/day disclosure. Publishing an integer age would require periodic updates,
leave offline profiles stale and reveal when the age changed.

Years range from 1 to 9999. The supplied parts must describe at least one valid
Gregorian date, so February 29 without a year is valid. Clients display only the
published parts and warn that a full date is linkable and can be copied.

With a known year, age is computed at an explicit UTC date from the earliest
and latest valid dates. A possible future birth date or an absent year leaves age
unknown. February 29 birthdays use March 1 in non-leap years. Publication
requires 18+ self-attestation and, when a year is supplied, a youngest possible
age of at least 18. The node validates structure. Self-reported age cannot prove
adulthood.

Age search matches only when the entire possible birth interval falls within
the selected cutoffs. The client reapplies the same condition to signed records
and reports partial coverage when a node skips the virtual filter.

### Public names and height

The optional public name lets people name themselves without a registry. It is
non-unique and can be copied by impostors. Desktop and mobile clients prefer
the locally assigned contact name and use verification marks and safety-number
comparison to communicate identity. The public name follows the profile text
rules and is empty on tombstones.

Height is optional, in whole centimetres, with inclusive bounds of 50–272.
These are physical validation bounds, so an older verifier rejects a profile
outside them. Search maps a missing lower or upper bound to the corresponding
edge and rejects reversed bounds. A height filter excludes profiles with no
height. Nodes and the client recheck use the same integer units and bounds.
Fitness is represented separately by `fitness_level`.

### Habits and biography

Clients render the biography as literal text. Line feeds keep paragraphs readable,
and each line follows the shared profile text rule. Nodes and clients reject text
over 500 code points or text that violates that rule. Search omits the biography.

Habit filters exclude profiles that omit the selected field. Ordered habits
support ranges. Pets use the shared scale registry so all clients can reuse
their existing pickers and distinguish an omitted answer from an explicit no.
The scale leaves room to add kinds of pets.

The 32-condition search limit accommodates filters on all fields. Conditions
apply together within the scan bounded by `max_scan_rows`.

### Categorical scales

Numeric codes make exact filters independent of language and spelling. Zero means
unpublished. Verification accepts unknown codes, search treats codes above the
known maximum as unspecified, and clients publish only known codes. A filter
using a value above the node's maximum matches nothing for that value.

Preserve assigned codes after release. Append unordered options and insert
ordered options into the gaps between existing codes. Inclusive ranges can then
match new values inside those gaps, even on older nodes. Education, career
ambition, financial philosophy and fitness support ranges. The shared scale
registry defines the values and clients translate their labels.

`search_only` (tag 58) is protected metadata: it requires `deleted = true` and no
`previous` condition, and selects the search-withdrawal signing domain. Decoding and re-signing
preserve that purpose. It cannot authorize ordinary storage or account/device decisions.
Ordinary deletion requires an owner-signed conditional record (`previous`, tag 57).
Legacy unconditional tombstones remain readable through explicit historical/search verification,
but ordinary verification and storage admission reject them because old Hide used the same bytes.

## Node protocol

One request message per protocol, each a `oneof`; every reply carries a `Status`. Identifiers
are raw bytes: the peer ID of an identity is SHA-256 of its public key, a mailbox address is
SHA-256 of the device public key (32 bytes each).

- **`/dyapp/node`**: `info` returns the node's roles and limits; zero means "no such limit" or
  "role not served". A search node also reports `search_fields` (the `Profile` field numbers it
  filters on) and `max_search_profile_bytes`. Every store node reports the shared
  `search.min_profile_pow_bits` in `min_profile_pow` and enforces it on profile writes.
- **`/dyapp/profile`**: `publish(SignedRecord)`, `get(peer_id)`, `heartbeat(SignedRecord)` and
  node-to-node `replica_put(SignedRecord)` and `inventory(peer_id)` → stored version or
  `STATUS_NOT_FOUND`, without the record. Publish fans out to the five DHT holders and waits for
  two distinct stores, or one local store with no routing peers. `replica_put` verifies and stores
  without forwarding. Equal/newer holder versions yield `STATUS_STALE` with a verified record.
  A heartbeat advances profile liveness to its signed time only when newer and within 10 minutes of the
  node clock. A stale publish or replayed heartbeat does not extend retention. Successful
  publishes and heartbeats start node-driven version repair, once per rolling hour per key;
  only older or missing holders receive a signed record, within the 75 % traffic budget.
- **`/dyapp/keypackage`**: `publish` and node-to-node `replica_put` carry a device-signed
  `KeyPackageRecord` to the profile's owner-derived replicas. Nodes require a current certified
  device, check the outer signature, size, expiry and MLS suite header, and cap stock per mailbox.
  Unauthenticated `fetch(owner, mailbox, profile_version, slot)` consumes an ordinary package
  locally before reply, or returns the reusable last-resort package. Clients verify the full MLS
  KeyPackage and profile version before use; replicas cannot guarantee global single use.
- **`/dyapp/mailbox`**: `challenge` returns a nonce bound to the connection; `fetch` and `ack` are
  signed by the mailbox's device key and carry that nonce. `put` stores an `Envelope` once per
  random 16-byte id, so it needs no nonce; the acceptor confirms two distinct replica holders.
  Client profile/mailbox puts cost five request units; pending writes are capped at 64 and
  expire after 10 seconds with `STATUS_FULL`. A node forwards a signed ack to the other replicas
  verbatim as `replica_ack`; they check the signature and mailbox address, not the nonce. A
  `revoke`, signed by the device key without a nonce, is forwarded the same way as
  `replica_revoke`, and repair carries the unexpired ones. A `revoke` signed by the identity key
  with the `owner` binding a revoked device signed, kept in the profile, closes that device's mailbox. For
  repair a node sends `inventory` (the ids it holds) and gets `missing` back; envelopes move
  between nodes as `replica_put`, signed by their senders and checked like a `put`.
  `group_fetch(topic, after_seq, limit)` uses the 32-byte MLS epoch topic as a bearer read capability
  and returns `next_seq` (response tag 8). It has no signature, challenge or ACK, returns only
  unexpired message-class rows and preserves shared messages for other members and the normal TTL.
- **`/dyapp/mailbox-push`**: after a fetch with `watch`, the node pushes new envelopes over the
  same connection; the device still acknowledges with an ack.
- **`/dyapp/media`**: `keep` is the owner's signed, versioned list of blob hashes (SHA-256) and
  returns the ones still `missing`. Its signed `time` must be within 10 minutes of the node
  clock; the same version and list with a newer time refreshes media liveness, while replaying
  it does not. Inactive owners' keeps expire after `limits.profile_ttl_days`; shared blobs stay.
  `conditional_keep` (request tag 10) carries an owner-signed `MediaKeepIntent`: origin snapshot
  queries and exact conditional writes bind the authenticated requester. Its response includes
  `keep_state`; only committed origin writes set `keep_applied`.
  Node-only `keep_catchup` (tag 11) carries a fresh signed target and descending ancestors, at most
  256 records within the history page byte budget (1 MiB plus record framing). Every signed record
  is at most 1 MiB. Ancestors may predate the owner TTL; the target must remain within it and
  at most ten minutes ahead of the node clock. Segments stage proofs without changing live lists.
  Once they reach current ownership, only the final target is applied atomically.
  `MediaResponse.keep_progress` (tag 10) reports accepted-ancestry `ready` and the next supplied ancestor
  revision. An accepted target may already be an ancestor of a newer head. Optional `target_current`
  (progress tag 3), returned only with ready progress, compares the exact supplied signed target and
  revision with current ownership at reply observation. Only explicit `true` establishes this match;
  absent on older implementations or pending replies never establishes admission. The predicate is
  not a promise against subsequent owner changes and reveals no newer record, revision or hash list.
  It never reveals current ownership or sets `keep_applied`; conflicts return `STALE` without
  progress. Older nodes answer `UNSUPPORTED`; callers must not fall back to legacy keep.
  Automatic repair catch-up is still planned.
  `put` sends a listed blob unsigned once, up to 6 MiB. At or below `media.shard_threshold`
  (default 1 MiB), the acceptor forwards whole copies to five DHT points and confirms two
  distinct holders. Above it, K = ceil(size / 1 MiB), M = 4; `MediaManifest` holds the blob
  hash, length and ordered shard hashes. `replica_put(MediaReplicaPut)` carries either whole
  data or a manifest plus the persisted signed keep or attachment. `shard_put(MediaShardPut)`
  carries that same authorized manifest, an index and data; `shard_get(hash, index)` returns
  a shard. Stored whole copies, signed authorizations and individual shards are at most 1 MiB.
  Receivers verify signatures, index, length and SHA-256, require the hash in the latest keep
  (or a valid unexpired attachment), and never forward replica requests. The first manifest
  wins; conflicts are `INVALID`, while a verified whole copy takes precedence.
  Older keep timestamps are valid on replicas within the owner TTL and cannot refresh liveness.
  Sharded writes confirm two distinct manifest holders and K indices; an isolated node can
  confirm its one local manifest. Remaining replicas fill in the background.
  Client puts and owner quotas count bytes × 5 for whole copies or ceil(bytes × (K+M)/K)
  for shards; node puts count their payload against peer limits. `get(hash)` returns a verified
  whole copy or assembles K valid shards and checks the final blob hash, billing reply bytes.
  Assembly uses the shared 75 % traffic budget with at most four active reads and no cache.
  A decoded hash mismatch deletes only local manifest/shards and returns `NOT_FOUND`;
  ownership lists stay for reupload. All selected store holders must also serve media while
  these roles share one DHT.
  An accepted `keep` starts bounded node repair before returning `missing`: up to 256 hashes,
  one `have(MediaHave)` per current holder, one inventory per hash per rolling hour.
  `MediaPart` has a blob hash and optional shard index; no index means whole copy/manifest.
  `MediaResponse.inventory` partitions allowed parts into `present` and `missing`, includes
  manifests and names available whole copies. Untrusted peers or peers outside the nearest
  replica-key neighbourhood receive no entries. Only missing items are written; rebuilding
  verifies the final blob hash and carries the signed keep. Repair shares the 75 % assembly
  budget and media dispatch limits. With no copy/K indices, or an incomplete check, the keep
  reply requests a client reupload. There are four active keeps with fifteen-second deadlines;
  local availability without repair remains the fallback when admission is unavailable.
  `attach` is a signed chat attachment: blob hashes, the SHA-256 of a release secret and a
  creation time; `release(secret)` drops it on that node, so release every replica holder.
- **`/dyapp/search`** (search role): `publish(SignedRecord)`, purpose-separated
  `withdraw(SignedRecord)` (tag 5), and `heartbeat(SignedRecord)`. Withdrawal records remain
  fetchable through `get` for authenticated catch-up but never appear in query results;
  their retained bytes count toward index storage quotas. Clients do not downgrade withdrawal
  to legacy publication when a node reports unsupported.
  `Heartbeat.version` names the owner's current profile version, and a
  search node holding an older one answers `STATUS_NOT_FOUND` (store nodes ignore the field).
  `query(SearchQuery)` takes up to 32 `Condition`s (`OP_EQ`, `OP_IN` with up to 16 values,
  inclusive `OP_RANGE`) and returns `SearchHit`s (key hash, version), the `applied` fields and
  `partial` when the scan budget ran out; `get(SearchGet)` returns up to 50 records, cut at 1 MiB.
- **`/dyapp/inventory`** (search role): node to node, `InventoryRequest(topic, after, before)`
  returns up to 10 000 `SearchHit`s of that gossip topic sorted by key, for catch-up; `before`
  is an exclusive upper bound, empty (as from an older node) means none.
- **`/dyapp/digest`** (search role): node to node, `DigestRequest(topic, bucket?)` returns
  exactly 256 hashes of 32 B: the buckets of the topic, or the sub-buckets of one bucket;
  `INVALID` for a topic past 15 or a bucket past 255.

### Search pagination

Search cursors are optional bytes. In `SearchQuery`, tag 4 is absent for legacy sampling,
empty to start pagination, and nonempty to resume on the same node. In `SearchResponse`,
tag 13 is absent for legacy replies, empty when the scan is exhausted, and nonempty when
the client can request another page.

### Rejection hints

The response schemas reserve additive hints for limits checked by the receiving node:

| Message | Field | Tag |
|---------|-------|-----|
| `ProfileResponse` | `max_bytes` | 4 |
| `ProfileResponse` | `required_pow_bits` | 6 |
| `MailboxResponse` | `max_bytes` | 6 |
| `MediaResponse` | `max_bytes` | 5 |
| `SearchResponse` | `max_bytes` | 8 |
| `SearchResponse` | `required_pow_bits` | 9 |

`max_bytes` describes the size bound for a `STATUS_TOO_LARGE` rejection;
`required_pow_bits` describes the node's profile PoW threshold for a `STATUS_INVALID`
rejection caused by insufficient PoW. Zero means not reported, including replies from older
nodes. Mailbox replies now report the exact checked signed-envelope payload bound for client
puts, local stores and repair batches; a batch ending in `DENIED` keeps that priority and clears
the size hint. Profile client publish, replica put and local stores also report their checked
payload bound; send and accept constants are separate and both 1 MiB today.
Store and search publication report the required difficulty only for insufficient profile PoW.
Search publication also reports its local encoded-record size bound. Gossip and catch-up use a
separate fixed 64 KiB accept bound.
Media service rejections report the checked blob or signed-record bound: 6 MiB for client
uploads, 1 MiB for replica data and Keep/Attach authorizations. Node upload dispatch preserves
the upload hint; shard manifest validation retains its existing `INVALID` result.
Client retries and validation of reported values are also planned.

### Clock hints

Additive `uint64 server_time` fields carry the node's Unix time in seconds:

| Message | Tag | Intended use |
|---------|-----|--------------|
| `NodeInfo` | 10 | Node clock from `node.info` |
| `ProfileResponse` | 5 | Signed-time `STATUS_INVALID` |
| `MediaResponse` | 6 | Signed-time `STATUS_INVALID` |
| `SearchResponse` | 10 | Signed-time `STATUS_INVALID` |

Zero means no hint, including messages from older nodes. Prior tags, including size and PoW
hints, are unchanged; legacy decoders ignore the added fields. Fixed-wire tests in
`rust/bootstrap/tests/compatibility.rs` cover both directions. The node fills `NodeInfo` on
`info` and uses the validation clock snapshot for signed-time `INVALID` replies: profile/search
heartbeats, direct media keep/attach, and replica/shard authorizations (future skew or existing
retention expiry). Invalid signatures, versions, hashes and other failures leave the hint zero.

The client records nonzero hints by node Peer ID in a bounded, process-local set of at most 64
entries. Fewer than three distinct nodes cannot install an offset. With three or more, the collector
exposes the median of `server_time - local_time` to signing paths; a zero hint means an older
node and never an epoch sample. The set is refreshed by new replies and resets at process start. This
is a skew workaround, not clock consensus: one outlier cannot move a three-node median, while a
majority of lying nodes can.
Monotonic deadlines, retry scheduling and message timestamps never use this offset.
Existing freshness rules are preserved; this field does not introduce a new validation window.
Startup seed checks request `info`; heartbeat, direct and conditional keep, state query and attach
sign with the corrected time. Device-clock guidance for an unverified offset remains planned.

## FFI boundary

Protobuf types do not cross the FFI. `rust/ffi` exports UniFFI types; see the
[FFI contract](ffi-design.md).

## Network namespaces

`dyapp-p2p-net::Protocols` can derive namespaced protocol IDs and search topics from a
validated network name ([P2P networking](p2p-networking.md#protocol-namespaces)).
Protobuf packages, schemas and field numbers are shared across networks. Configured swarm
builders and node services use the same `Protocols` for negotiation, codec limits, role checks
and gossip topics. Different namespaces cannot negotiate the application RPCs or gossip,
although the common transport can connect. `dyappd` selects the IDs from `network.name` and
binds its storage to that network; legacy constructors use the public IDs. Foreign-peer
disconnect policy remains planned.

## Evolution rules (proto3)

Additive typed fields keep compatible operations usable across independent
upgrades. Version negotiation would add rollout and fallback paths without
solving retention of older signed records. Generic attribute maps would make
validation and older clients' interpretation of security requirements ambiguous.

Ship a tightened request in a new variant and retire the weaker variant after
supported clients migrate. An additive field would leave the old request usable.
Keep replica placement and shard layout in protocol constants or record metadata.
Deploy readers before writers when changing that metadata. Node advertisements
cannot define placement.

- **No versions.** Protocol IDs and packages carry no version. Messages change only by new
  fields and new `oneof` variants.
- **Field numbers are permanent.** A field can be renamed but never renumbered or retyped. When
  removing a field, add `reserved <tag>;` so the number is never reused.
- **Defaults are indistinguishable from absence** for scalar fields (`0`, `""`, `false`). Use
  `optional` when "unset" must differ from "false", as for `has_kids`.
- **Unknown fields.** An older node parses a message with new fields without error but does not
  understand them. Signed payloads are stored as received, so the fields survive. An unknown
  `oneof` variant decodes as empty and is answered `STATUS_UNSUPPORTED`; the client tries
  another node.
- **Type changes** are breaking: use a new field number and reserve the old one.
- **Packages are part of the type name**: `dyapp.profile.Profile` and any other `Profile` are
  unrelated types on the wire.

For each proposed change, identify which side owns the value, whether an older client still works,
and whether older nodes can read records written under the new rule. Apply this checklist:

| Class | Older-client verdict | Rule and current limit |
|-------|----------------------|------------------------|
| 1. Profile composition | Existing fields work; displaying a new attribute needs a client release. | Add typed fields with permanent tags and safe defaults, not a generic attribute map. Nodes retain unknown fields in signed bytes. `Profile::encode_preserving(original)` retains unknown top-level fields and untouched nested `Photo` bytes during an edit; callers must use its result when signing an edited profile. Ordinary `encode_to_vec()` and `sign()` still discard unknown fields. Reserve retired tags. |
| 2. Size limits | Existing-sized records work; a lower send limit can reject an old client's write until it handles `max_bytes` and retries. | Separate client-send, network-accept and wire bounds; report the exact checked object size. Follow the [two-release raise/lower rule](bootstrap.md#limits-and-abuse). The node sends hints today; client validation exists, but client retry is planned. A raised limit does not make an old client send larger records automatically. |
| 3. PoW difficulty | Existing proof works while it meets the node minimum; a higher minimum can reject an old client until it recomputes. | Report `required_pow_bits` only for insufficient difficulty, not malformed content or clock failures. Store and search publish, and search heartbeat, send the hint today; client recomputation is planned. Never accept an untrusted hint outside the client's compiled bound. |
| 4. Media replication | Changing the node's replica count needs no client release: the client uploads once. | Readers must retain old layouts. Current node readers require exactly K+4 shard hashes, so variable parity needs a node reader release before new writers. Changing the 1 MiB K unit first needs an additive `shard_size` field defaulting to 1 MiB; this is planned. Neither layout change is safe merely because a manifest lists hashes. |

Clients treat hints as untrusted ([protocol evolution](#evolution-rules-proto3)): zero
means absent, including older nodes. `dyapp_p2p_net::hints::Limits::with_hints` keeps the
client's compiled floors, lets a hint raise PoW up to 20 bits and lower sizes, and skips a node
whose profile size hint is below 64 KiB, media hint below 256 KiB or PoW above 20 bits. No client
calls it yet; shrink/retry once and background PoW recomputation remain planned. A change that
tightens security is a new `oneof` variant, not a new field; `NodeInfo.capabilities` lists
optional features, and unknown values are ignored.
