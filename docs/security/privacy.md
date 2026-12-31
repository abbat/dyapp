# Privacy & Metadata Visibility

> **No anonymity guarantees today.** Messages sent through `rust/client` and Linux desktop are
> MLS ciphertext, while metadata remains visible; profiles are signed but public by design
> ([Encryption & Security Status](encryption.md)). This page
> lists who can see each piece of data now, and what the target design would
> change. Even the target design does not hide all metadata.

## Privacy guide

On Linux, Windows, macOS, Android and iOS, **Settings → Privacy → Your privacy in dyapp**
opens the [English](../manuals/privacy.md) or [Russian](../manuals/privacy.ru.md) guide in
the system browser. The app selects the guide from its current language and uses English
for other languages. It opens the fixed project URL only when the user selects the action.

### Why

The shared guide keeps the disclosure current across clients. Opening it requires the browser
and a network connection. The app passes only the selected manual URL to the browser.

### App-switcher snapshots

On Android, recent-apps screenshots are disabled on every supported version. Android 12/12L also
sets `FLAG_SECURE` at all times, so screenshots are blocked even with the setting off. Android 13+
sets it only while the app lock is active or **Settings → Privacy → Block screenshots** is on; the
setting is off by default and survives recreation.

On iOS, every inactive or background scene phase places an opaque cover over the app, regardless of
whether a PIN is configured. Active use removes the cover without changing the selected identity.
The iOS screenshot-blocking setting is planned.

## Observers

| Observer | When |
|----------|------|
| Bootstrap operator | Anything sent to or stored by a bootstrap node |
| Any libp2p client of bootstrap | Can read every profile and put into any mailbox; cannot read or ack another device's mailbox |
| Network on path (ISP, Wi-Fi) | Connection metadata only: libp2p traffic is Noise or TLS 1.3 encrypted |
| Peer you connect to | Your IP address and whatever you send (direct P2P/WebRTC reveals IPs by design) |
| Local device | Everything stored on it: the MLS state is sealed under a key the platform key store wraps, but the client store (messages, contacts, profiles) is plain SQLite |

## v0.0.2 distribution and client data controls

The tagged release workflow publishes project builds on GitHub Releases. Android users can
install the APK directly. The iOS release build produces an unsigned IPA and the manual describes
signing the release source for device installation. The project publishes the software. The user
chooses which nodes the app contacts. Operators decide how they run their own nodes and handle
logs, replicas and backups. Desktop can also run a node local to the installation, whose data
is separate from the selected identity's store.

| Control | Current behavior |
|---------|------------------|
| Access | The selected ID can see its local profile, chats, contacts, saved profiles and privacy preferences through the app. A published profile can also be fetched by Peer ID. |
| Export | There is no general in-app personal-data export. Desktop file-key backup instructions cover the key file. Android and iOS exclude the identity directory from platform backups. |
| Erasure | Managed ID removal clears the local slot. Desktop legacy and damaged slots have separate recovery rules. Clear chat and profile withdrawal have the limits described under [Retention](#retention). |
| Retention | Node defaults are 24 hours for envelopes, 168 hours for attachments and 30 days for profiles. Repair, fresh publication or heartbeat, and independently held copies affect how long specific data remains. |

See the [desktop storage contract](../development/desktop-identity-storage.md#multiple-identity-layout)
and the [Android](../manuals/android.md) and [iOS](../manuals/ios.md) manuals for each platform's
removal and distribution behavior.

## Field visibility

The group MLS API derives a separate 32-byte routing topic for each group epoch. Bootstrap
`group_fetch` and TTL-preserving replication are implemented, while production membership and
publishing are later stages, so the app does not yet publish group messages. A holding node and
anyone given the bearer topic can fetch its ciphertext; the node also sees topic timing and the
reader's IP. Message plaintext, Commit and Welcome remain protected as described in
[Group chats](../design/group-chats.md).
The approved invite design also keeps link capabilities and join requests inside personal-mailbox
E2E messages. Stored link secrets are AES-GCM sealed with `(group_id, link_id)` AAD; requests carry
only an HMAC proof, never the raw secret. The link creator and approving owner/admin learn the
requester identity/device and request time, as required for admission; bootstrap sees only the
ordinary mailbox metadata.

Source: `rust/bootstrap/src/service.rs`, `rust/bootstrap/src/storage.rs`,
`rust/bootstrap/src/rate_limit/persistence.rs`.

| Data | Who sees it today | Protection today | Retention today | Target protection | Residual risk even in target |
|------|-------------------|------------------|-----------------|-------------------|------------------------------|
| Envelope `ciphertext` | Operator, the device holding the mailbox key | MLS ciphertext from `rust/client`; the node cannot check what other clients put | Until acked or the TTL (default 24 h; repair can extend it, see [Retention](#retention)) | E2E AEAD, only recipient decrypts; plaintext padded in size buckets starting at 1 KiB, with a 96 KiB bucket for maximum-size text | Size bucket and timing |
| Envelope `class` (message or signal) | Operator, mailbox replicas | None; the node needs it for the signal quota | Same as body | Same | Operator counts a mailbox's signals, not which kind |
| Mailbox address, sender key, put time | Operator | Only the device can fetch or ack ([bootstrap](../architecture/bootstrap.md#served-protocol)) | Same as body | Sealed sender: a fresh key per envelope, the sender only inside the ciphertext | Operator learns which mailbox gets mail and when, and the sender's IP |
| Profile fields (optional name, partial birth date, country, location, income, kids, goals, gender, orientation, profession, company, industry, career stage, work-life balance, interests, photo hashes, …) | Operator, any client (`/dyapp/profile` `get`), network | Public by design, signed by the owner ([ADR 0003](../decisions/0003-public-signed-profile-encrypted-private-data.md)); empty fields are not published | Until 30 days (`limits.profile_ttl_days`) after a newer profile publish or fresh signed heartbeat, tombstone included | Same; location is a place name (city or district), never coordinates, and optional (see below) | Everything published is readable by anyone and cannot be reliably withdrawn; combined with peer ID and IP it can identify a person |
| Profile `peer_id` | Operator, any client, network | Derived from the identity public key | Same as profile | Same | Stable identifier links all activity of one user |
| Client IP address | Operator (TCP connection), network | None | Not stored by app code (bootstrap has no logging); reverse proxies/hosting may log it | A client proxy or Tor is research, not designed | Nodes link the IP to identity on publish, heartbeat, fetch and media requests, so several profiles of one person are linkable; calls with verified contacts reveal IPs to the peer |
| Video frame content | Peer; network once transport exists | None: SFrame exists in `rust/video` but no media path uses it | Not stored | SFrame | — |
| Video frame sizes, timing and SFrame header | Peer and network path | None | Not stored | Unencrypted by design | Resolution, frame rate, call duration |
| SDP / ICE candidates | Whoever relays signaling; no signaling channel exists yet (bootstrap has no endpoint for it) | — | — | Encrypted signaling (not designed); relay-only ICE until the contact is verified, a setting for every call (planned) | IP addresses of verified contacts inside ICE candidates |

Interest tags are public profile fields. Profile verification requires a canonical tag (trim,
Unicode lowercase, NFC) so an externally authored variant cannot create a second search spelling.
Client controls for entering or searching interests are planned; the Rust core provides the
canonicalization helper for them.

## Message request and link display

Linux Chats keeps an unaccepted first message in **Message requests** with an explicit request
marker until a reply or match opens the conversation. Chat text stays plain text: the client
makes no clickable link or remote preview from it. For HTTP(S) URLs in history, it shows the
host parsed by the WebView URL API beside the text, including punycode for internationalized
names and the destination after any `user@` prefix. Malformed URLs remain plain text. This
helps reveal a misleading link but does not establish that the destination is trustworthy.
Other app surfaces have not yet adopted this display.

## Message reactions

Desktop and Android reactions use the same authenticated MLS interaction and personal-mailbox path
as other chat signals. Chat members and their devices see the emoji, target message and reactor
Peer ID. Bootstrap nodes and replicas see the ordinary signal class, destination mailbox, timing,
payload size and retry pattern, but not the reaction plaintext. Local reaction rows and recent
emoji choices are plain SQLite in the identity-owned store; search and public profiles expose none
of them. Removing a reaction synchronizes a tombstone so an older add cannot revive it, while
previously delivered copies, remote backups and screenshots cannot be recalled reliably. Message
deletion and Clear chat remove local reaction rows. The iOS reaction picker is planned.

## Mute

Linux Chats and the Android chat menu can mute a peer. Muting only stops notices for that peer's
messages, requests and likes: mail is still received, stays unread and counts in the Chats badge,
and the peer can tell nothing changed. The flag is stored in the local client store and goes,
end-to-end encrypted, only to the owner's other devices; it is never published.

## Retention

### Safety-number clipboard

The desktop comparison panel copies the grouped safety number only on an
explicit click. The native command recomputes it from the active identity and
selected peer. The clipboard plugin's sensitive write asks the desktop clipboard
manager to omit it from history where supported. The WebView Clipboard API
lacks that hint, and restricted reads on WebKitGTK make browser-only expiry
unreliable. The WebView can call the scoped safety commands. General clipboard
plugin commands are outside its permissions.
After 60 seconds the WebView asks a Rust command to read and clear the clipboard
only if it still holds those exact bytes and no later in-app copy superseded
it. The Rust read runs off the GUI thread. A changed value or failed read is
left alone. History exclusion is a hint; expiry can be delayed by a suspended
WebView. An external copy of identical bytes, or a change between the read and
clear, cannot be distinguished. Expiry is best effort, not a security
guarantee. Ordinary Peer ID copy has no timed cleanup.

The node config sets `limits.message_ttl_hours = 24`; an envelope is kept until the device acks
it or the TTL passes, and `dyappd` deletes expired envelopes every hour. Exception: mailbox
repair gives a repaired copy a new TTL, so an envelope its device never acks can outlive the TTL
([lifecycle](../architecture/bootstrap.md#mailbox-envelope)). An encrypted delete cannot remove
an unread original while its recipient is offline: only that device can sign the mailbox ACK.
A node that misses a forwarded ACK, an uncooperative node, backups and screenshots may keep copies;
there is no guaranteed remote erasure. A chat attachment
is kept until `limits.attachment_retention_hours` (default 168) passes, also deleted hourly;
recipients do not release it, so every device of the chat can still fetch it. Its preview travels
inside the encrypted message, and the client downloads a stranger's original only on a tap
(`attachment::auto_download`); blurring their preview is app work. A device keeps an original it
opened up to the limit in Settings, default 256 MiB, sealed under a key from the identity's sealing
secret; the rest of the local Store is plain SQLite, descriptors and previews included. Clear chat,
a lower limit and removing the identity erase these files, as far as the disk's own erasure goes,
and a Linux client that finds its device revoked removes a managed identity slot by itself.
After a fresh verified revocation, the legacy root credentials are erased and only allowlisted
legacy entries move to `profiles/.legacy-revocation/` with a root/owner/device/digest journal.
Unknown files, manual copies, node data and other profiles are preserved. This is bounded local
quarantine, not a guarantee of physical erasure; interrupted cleanup resumes from the journal.
Android uses the same managed-slot boundary; legacy-root cleanup is planned separately. A
profile, tombstone included, is deleted hourly once its owner
has neither published a newer version nor sent a fresh identity-signed heartbeat for
`limits.profile_ttl_days` (default 30). A heartbeat advances liveness only to its signed time,
within 10 minutes of the node clock and newer than the stored time; replayed heartbeats,
stale republishes and media requests do not extend profile retention. The node thereby learns
roughly when each owner was last active. Media blobs listed in
an owner's `keep` stay until that list is replaced, the owner's signed media liveness is older
than `limits.profile_ttl_days`, or disk pressure evicts the keep. Signed keep time must be
within 10 minutes of the node clock; replay does not advance liveness. Shared blobs remain
while any other keep or unexpired attachment holds them
([Bootstrap](../architecture/bootstrap.md#served-protocol)). Backups and replicas
(if an operator adds them) keep their own copies.

Node caches and moderation metadata have separate retention. `peers` and `anchors` contain
multiaddrs with Peer IDs/IP addresses. After the first full maintenance interval (one hour by
default), each maintenance run replaces both snapshots, writing an empty file when the corresponding
routing table or anchor list is empty. Only outbound peers that confirm their role in the current
run enter the anchor list. `deny.db` keeps operator entries and free-form operator notes until
explicit removal. Received signed lists expire 30 days after first local receipt of each accepted
version. Startup, maintenance and operator reads prune expired payloads. A bounded version marker
remains while that signature could still be accepted. A persisted clock high-water mark prevents a
wall-clock rollback from reopening an expired interval. The payloads and markers share 1,000 slots.
Neither cache nor a received list establishes current activity.
`abuse.db` is written on a clean shutdown with request budgets for one second, reputation strikes
for `limits.ban_minutes` and byte counters for the current second. It stores HMAC-SHA256 values of
peer/sender keys and IP groups under a separate random key in the same database, not raw IP
addresses. These keyed identifiers expire with their budgets; possession of both the hashes and
their key still permits a dictionary guess of a known IP group.

Client Clear chat removes visible text/media/reactions/operations and unaccepted outbox writes, but keeps
key-only cleared/replay marks for 31 days, conversation/open state, saved packs/recents and
`sticker_shared_packs` historical peer/PackID proof for legitimate late responses. The separate
**Forget shared packs** action revokes the contact's proof and cancels pending and unaccepted pack
responses. It preserves saved packs, accepted deliveries and the response cooldown.
Originals and saved packs have separate
bounded caches and explicit controls; identity removal deletes the owned slot but cannot guarantee
physical flash erasure. The local database remains plain SQLite under the platform-protection
decision in [Client local storage](../design/client-local-storage.md).

Target: nothing is kept forever. The operator may delete any data at any time; under a full quota
the data of the longest inactive profiles goes first
([ADR 0009](../decisions/0009-message-delivery-and-storage.md)),
and profile deletion is a signed tombstone (implemented on a single node) that
nodes honour best effort, without a guarantee ([ADR 0011](../decisions/0011-best-effort-deletion.md)).

## Age and location

The signed profile accepts independent optional birth year, month and day
([partial birth date](../architecture/protobuf-schema.md#partial-birth-date)). Month/day without a
year reveals a birthday but leaves age unknown; with a year, the core derives a
possible-age range. No app publishes the new fields yet. A full date reveals
more than a year or month/day alone. The planned client defaults all parts to
absent, previews exactly what will be published, and warns about a full date.
Every publish requires explicit 18+ self-attestation. With a year, the youngest
possible age must also be at least 18 on the current UTC date; without a year,
age remains unknown and the attestation alone is used. Missing parts are never
inferred. The Linux and Windows desktop page, Android, iOS and macOS edit and publish a profile
after fresh 18+ and public-data confirmations.

Search canonicalizes a supplied place against its embedded GeoNames country/place set.
A profile with no place, or an unknown country/place pair, is indexed in the country
bucket and is findable by country rather than by that place. On a full search node,
established profiles in this bucket are subsampled before named places; newcomers
remain subject to their separate quota ([search](../architecture/bootstrap.md#search)).
Omitting a place therefore reduces discoverability; it does not hide the public profile.

Hide from search is a pause, not erasure
([ADR 0036](../decisions/0036-search-visibility.md)): it takes the profile out of new search
results once a search node accepts the withdrawal, and showing the profile again reverses it. It
protects against strangers browsing search, for example after harassment. It does not guarantee
anything against someone who already knows the Peer ID, who can still open the public profile and
send a request, against copies already fetched, or against old or malicious nodes. Existing chats,
likes and requests keep working. Hiding from known contacts is not offered, because the app imports
no contacts; a separate identity per context is the stronger separation.

The whole profile is public by design
([ADR 0003](../decisions/0003-public-signed-profile-encrypted-private-data.md)):
every published field, including birth-date parts, location and optional sensitive fields,
is readable by anyone. That is a disclosure, not "safe" data. The target design therefore needs:

- no field published unless the user fills it in;
- location published only as a place name (city or district), never as coordinates, and optional;
- a warning before publishing that replicated data cannot be reliably withdrawn
  ([ADR 0011](../decisions/0011-best-effort-deletion.md)); the desktop page shows it
  with the current public preview and requires a separate acknowledgement for every
  publish attempt, cleared by edits and identity switching; mobile publication remains planned;
- documentation that peer ID + IP + age + location can deanonymize a user;
- photo metadata (EXIF, GPS, device) stripped on the client before any upload: `strip_metadata` in the core
  (see [FFI design](../architecture/ffi-design.md)). The Linux chat composer does not call it: it
  re-encodes every photo to a bare JPEG on a canvas, which also drops colour profiles and data
  appended to the file. The Android chat composer decodes the photo to pixels and has the core
  encode a new JPEG from them, so the original file's metadata is not sent. iOS calls
  `strip_metadata` after ImageIO, with 64 MiB input/output and 64-million-pixel rotated-decode
  bounds enforced by the core; the app setting and macOS call are planned;
- a heartbeat at most once a day at a random time, so `last_seen` does not track app use
  (done in the core: `Store::search_heartbeat_due`); the
  "active since" search filter still lets any searcher learn, to about a day, when a profile last
  sent a heartbeat or update;
- presence sent only to matches, as a coarse "active recently" signal at most once an hour on app
  open, and hidden with one setting; a match can still log roughly when the user opens the app
  ([presence](../design/presence.md), planned);
- read receipts off by default and sent only to the chat partner as "read up to" one message;
  typing indicators never go through mailboxes ([read receipts](../design/read-receipts.md),
  planned);
- a planned push wake with no app-defined data in the provider-visible payload.

### Planned push payload contract

A push only asks the device to wake the app. The provider-visible payload may contain the
platform-required wake envelope, but no app-defined data, alert title or body, sender, peer or
profile ID, conversation or message ID, message content, or event type. After waking, the app
fetches encrypted data over its normal connection and decides locally whether to notify the
user. The provider still sees the destination device token and push timing, and may correlate
these with its own records; an empty payload does not hide that metadata. Push transport and
token registration are not implemented yet. The
[provider decision and migration contract](../design/push-notifications.md) selects OneSignal for
the initial Android/iOS adapter and retains the no-push fallback.

### Local notices

The Linux desktop client sends the session's notification server one notice when a mail pass
leaves more unread items or unanswered likes and the window has no focus. By default it holds only
the fixed "New message" text, so a lock screen shows neither the name nor the message, and it
replaces the previous notice. The identity's settings can turn it off, or add the sender's name, or
the name and up to 200 characters of the message, which then reach the notification server and may
show on the lock screen. Only an open chat adds them: a message request and a like stay fixed, so a
stranger's words never appear unasked. The text is escaped, because a server may read the body as
markup. A click on the notice shows the window; a server without actions just shows the notice. The
Windows client posts the same notice under the same rules as a toast, with its text as plain text,
and a click on it while the app runs shows the window. Being portable, it has no Start menu
shortcut, so at launch it names its notice sender under the user's own registry key
`HKCU\Software\Classes\AppUserModelId\com.dyapp`, which stays after the folder is deleted; Windows
settings decide whether toasts show on the lock screen. Android, macOS and iOS follow below.

The macOS app does the same while it runs, also with the window hidden: when a mail pass leaves more
unread items or unanswered likes from peers that are not muted and the window has no focus, it posts
one replacing notice through the system notification service. It holds the fixed "New message" text,
and Settings can turn it off per identity or add the sender's name as read so far (else the short Peer
ID), or that name and up to 200 characters of the message with control characters turned into spaces,
under the same open-chat rule. These then reach the notification service, and System Settings decides
whether they show on the lock screen. macOS allows notices only after asking the user; the app asks
when the notice is turned on or on Allow, never at launch, and while notices are blocked Settings says
so and nothing is posted.

The Android app also receives the active identity's mail while it is closed: a JobScheduler job
requests a 15-minute period when a network is up, retries failed passes with platform backoff, and
Doze and App Standby can defer it further. The nodes therefore see receives while the app is not
open, and the job opens the identity key
even while the app lock is on, because that lock covers only the screens. When a receive leaves
more unread items or unanswered likes from peers that are not muted and the app is not on screen,
it posts one notice, replacing the previous one, as a private notification whose version for a
secure lock screen shows only the app name; a tap opens the app behind its lock. By default it
holds the fixed "New message" text. Settings can turn the notice off per identity, or add the
sender's short Peer ID (Android has no names), or that ID and up to 200 characters of the
message with control characters turned into spaces, under the same open-chat rule as Linux;
they then reach the system notification service and show on an unlocked screen or a lock screen
without a PIN, pattern or password. Turning the notice on asks for the notification permission,
which Android 13 and later grant at run time, and while Android blocks notices the card says so
and offers Allow.

The iOS app also receives the active identity's mail while it is closed, in the background refresh
windows iOS gives it: at the earliest 15 minutes after the last one, later or never as iOS decides
from how the app is used, and not while background refresh is off. The nodes therefore see receives
while the app is not open, and the task opens the identity key even while the app lock is on, because
that lock covers only the screens; before the first unlock after a restart the key stays closed and
nothing is received. When a receive leaves more unread items or unanswered likes from peers that are
not muted, the app posts one replacing notice with the fixed "New message" text, which a lock screen
may show as it names nobody. An app cannot hide its notice on the iOS lock screen, so what Settings
adds per identity, the sender's name as read so far or that name and up to 200 characters of the
message under the same open-chat rule, goes out only while Show Previews in iOS Settings is not
Always; with Always the notice keeps the fixed text. A tap opens the app behind its lock. iOS allows
notices only after asking the user, and the app asks when the notice is turned on or on Allow, never
at launch.

## Node health selection and fallback metadata

The [sufficient-node selection design](../design/node-selection.md) is implemented. Its bounded
exploration can disclose an existing operation's mailbox, profile, search or media interest to one
additional eligible operator in at most 5% of operations with a sufficient pool, or 10% while below
target. Exploration and recovery reuse real operations: no idle health traffic, broadcast probes or
persistent health/reputation history. Desktop and UniFFI foreground/background profile and media
reads share the same in-memory per-identity policy rather than resetting it per operation; their
single-node readbacks add no extra request. These limits reduce additional exposure but do not hide
metadata from the operators already contacted.

For seed outage recovery, each app installation also keeps up to 128 network-scoped Peer ID and
pinned-address pairs, shared by its profiles and outside account databases. This is a local history
of infrastructure endpoints, not a list of contacts and not a health score. Removing an account does
not remove installation-wide endpoint history; clearing the app's data does. Fallback adds no idle
probe and reuses the original connection operation, but cached operators may learn the subsequent
request just like an explicitly configured seed.

Attacks and verdicts: [Threat Model](threat-model.md#traffic-analysis).

## Rules for other docs

Do not write "no metadata leaks", "cannot deanonymize" or "never stored".
Link here and state the bound that applies (which observer, which field).
