# iOS profile identity slots

## Current boundary

This page describes the Swift iOS implementation. The macOS Tauri client uses direct login
Keychain credentials through the [desktop system-store contract](desktop-identity-storage.md#runtime-capability-contract)
and [desktop slot layout](desktop-identity-storage.md#multiple-identity-layout), without the
Swift wrapping-key layer. Pre-release Swift macOS stores are not migrated automatically.

`NativeSlotKeys` implements the shared mobile registry credential callback using those same iOS
accounts. Fresh wrapping uses exclusive Keychain insertion; existing-only wrapping refuses a
missing key instead of creating one. Missing credentials return absence, whereas access/unwrap
failures remain errors. The shell uses this callback through common `MobileIdentityRegistry`;
`IdentitySlotStore` projects native DTOs without implementing file, lifecycle or removal policy.
`RustBridge` retains one registry instance per application root, shared by foreground and background
helpers; each isolated UI root keeps its own instance and existing per-root legacy callback.
This preserves the native ownership view instead of constructing an independent view for every call.
Explicit unit-test registries remain independent. A controlled eraser
can reproduce cleanup failure; the common registry must still verify credential absence itself.

The iOS start screen now resolves a saved identity without creating
one. A fresh install shows an explicit Create action and a key-loss warning; a
missing or unavailable key shows recovery and Retry. An existing root
`identity.key` remains wrapped by the legacy Keychain item
(`com.dyapp.identity-wrap` / `identity-wrap`) and opens with the same Peer ID.
The common registry enumerates UUID slot directories, creates a
`pending` slot with an independent `profile:<lowercase UUID>` Keychain item,
atomically writes its wrapped key, verifies the reopened Peer ID, and marks it
`ready`. Its advisory lock serializes cooperating app processes. A malformed
marker is `damaged`; opening an incomplete or damaged slot never creates a key.
The store also exposes the root identity as `legacy-primary`, reads and atomically
writes `active-profile`, and resolves ready, picker, recovery or first-creation
states without generating a replacement key. An absent root file with its
legacy Keychain item still present is recovery, as is a pointer to that missing
root key. A malformed pointer falls back to the sole slot or the picker without
rewriting the pointer. The runtime uses this resolution for setup, ready and
recovery. Multiple candidates show a picker with selection controls.
The Application Support directory is excluded from backup, and Keychain items use
`AfterFirstUnlockThisDeviceOnly`. The network draft bridge resolves the selected UUID slot's
folder or the legacy root before calling UniFFI load/save; it does not create or select a key.
After app unlock, the app-owned `IdentitySession` resolves the selection on its dedicated native
IO queue. Until completion the root shows protected loading, never speculative Create. Retry uses
that same path. Startup checks the selected slot's active network on the IO queue. A missing active file routes
straight to the draft form; an unreadable file shows a retryable error and leaves the key and
file intact. Only an existing active file reaches Ready.
The shared network form now loads the selected identity's draft, falling back to its active
settings only when no draft exists. The blocking load runs off the UI thread and an unreadable
file displays an error without rewriting the file or key. Save draft writes through UniFFI off
the UI thread and does not activate the connection; a failed write keeps edits on screen. The
profile editor draft lives in the selected identity folder, so drafts for two identities do not
collide.
Shared native unit tests exercise distinct slot folders and verify that a damaged draft does
not alter the active settings or key file. They also reopen two slots with distinct draft and
active files. Native UI tests check form persistence across process relaunch, return to Ready
only after activation with the same Peer ID, and show that a damaged draft blocks Save; their
corruption fixture is DEBUG-only.
The iOS connection session constructs `ConnectionCheck.for_slot` with the application registry,
slot ID and expected Peer ID off the UI actor. Every actual run and activation reacquires native
admission; idle handles retain no registry lease. Each session owns one `ConnectionAttempt` before
its run is dispatched, so Cancel remains effective before registration. Retry creates a fresh
session/attempt. Blocking checks use a concurrent native IO queue, separate from serialized lifecycle
commands; cancelled attempts cannot activate or publish a late successful UI result. It maps row
outcomes into Sendable Swift values. The shared form now shows Check with ordered row outcomes and retains the checker so
Cancel can reach a running call; Retry starts another bounded run. Continue calls Rust
`activate` off the UI actor only after a compatible result for the current unchanged draft,
then opens the profile editor. A failed activation keeps the prior active file.
The form saves the draft before creating the checker, so an immediate Cancel cannot lose edits
before Rust `run` begins its own draft write.
The native iOS test matrix now uses a loopback `dyappd` to verify a pinned check and that
the active file appears only after explicit activation; the UI suites verify profile navigation.
The read-only Settings inventory calls `candidates()` and reopens ready keys on the dedicated
identity IO queue. It labels missing or unreadable keys as unavailable, keeps pending/deleting/damaged slots
visible, marks the selected slot, names both Keychain and local key file, and never changes
`active-profile` or creates a key. Its network link edits only the selected slot. Settings now
offers explicit Create and Switch actions through the app-owned coordinator; Switch calls the guarded
`select`, and the root screen reloads the newly selected slot's Active network before showing
Ready or its draft form. A failed precommit Create or Switch keeps the prior Settings selection
and shows an error. Core creation already selects the new identity; Swift must not select it again.
Create, Switch and Remove preserve the independent directory-persistence diagnostic after a
visible commit. A localized notice with acknowledgement survives navigation, setup and content
recreation within the app-lock gate. Unconfirmed persistence is not a retryable creation failure.
Selected ready UUID slots can be removed after a second confirmation; the root picker
requires an explicit choice of any survivor. Settings obtains removal eligibility and same-Peer-ID
local-copy guidance from native `removal_review`, rather than inferring either from row count.
Failure to read the review or publication state displays Retry and disables removal; an unreadable
publication state is never treated as an unpublished identity. Failed withdrawal exposes an inline
recovery choice in Settings, with the confirmed Peer ID and unconfirmed-withdrawal warning. Retry awaits a fresh
native result; Keep returns to the original removal action, and Remove anyway remains explicit.
No timed alert dismissal/reopening is required.

Desktop and Android already have UUID slots, an `active-profile` pointer,
incomplete and unavailable recovery states, and an explicit remove flow. Their
layouts are described in [desktop identity storage](desktop-identity-storage.md#multiple-identity-layout)
and [Android identity storage](android-identity-storage.md). iOS should use
the same visible states and slot IDs without copying a key between profiles.

## Decision for the iOS implementation

| Item | Contract |
|---|---|
| Local slot | Random UUID in `<Application Support>/<bundle ID>/profiles/<slot>/`; never a Peer ID or name. |
| Lifecycle | `state` in the slot directory: `pending`, `ready`, `deleting`; a malformed state is recovery `damaged`. |
| Wrapped key | `identity.key` in that directory, written atomically before `ready`. |
| Wrapping key | Separate Keychain account `profile:<slot>` under service `com.dyapp.identity-wrap`, with the current `AfterFirstUnlockThisDeviceOnly` accessibility. |
| Active selection | Root `active-profile` containing the UUID or `legacy-primary`, replaced atomically. |
| Legacy identity | Existing root `identity.key` and Keychain account `identity-wrap`, exposed as virtual slot `legacy-primary` without moving either. |
| Other local data | The network form reads and saves the selected slot's draft, falling back to active settings only when the draft is absent. The profile editor uses identity-bound `client.db` and imports old JSON only when the Rust draft is absent. |

The app enumerates the legacy file and UUID directories, not a second registry.
On startup it opens a valid active slot, otherwise the only slot, or shows a
picker when several exist. No slot means a creation screen. Creating a profile
reserves a fresh UUID directory with `pending` first, creates only that slot's
Keychain key and wrapped identity, reopens it to verify the Peer ID, changes the
state to `ready`, then selects it. A collision retries with a new UUID; it never
overwrites an existing directory or Keychain item. Slot mutations are serialized
across app scenes; a second app process must take an advisory
lock around enumeration and changes.

An existing root identity remains readable in place. A missing root key on an
upgrade is a recovery state if an active pointer or other local state refers to
it. On a truly empty installation the new creation screen requires an explicit
Create action. This changes today's automatic first identity creation and
prevents a missing key from silently becoming a different Peer ID. When all
files and Keychain state are gone, the app cannot distinguish a fresh install
from total local data loss; the creation screen must warn about key loss.

Opening derives the Peer ID from the unwrapped identity every time. A missing
file, missing Keychain item, locked Keychain, unreadable blob, malformed marker
or invalid active pointer never creates a replacement. The picker offers Retry
and a clear recovery reason. A corrupt active pointer falls back to the sole
usable slot or the picker, without changing any key. Switching invalidates old presentation
callbacks and future receive scheduling; already admitted native calls finish normally.
`IdentitySession` provides an app-owned presentation coordinator with protected initial loading,
a dedicated serial IO queue, single-mutation admission and owned completion delivery. Superseded
reads cannot overwrite a committed mutation; cancellation of its initiating Swift task does not
roll back or discard that native commit. Persistence acknowledgement is independent of readback.
The app retains this coordinator above the lock gate, so recreated content receives authoritative
selection and unacknowledged warnings. Startup, Retry, Create, Switch and Remove use it; screen-local
cancellation invalidates presentation effects without discarding a committed result. Changing the
selection retires the old chat owner and navigation before rendering its successor. Picker reads
carry replaceable tickets, and Settings continuations belong to a particular opening.
Chat work now opens through `MobileIdentityRegistry.open_chats` with the slot's existing-only
Keychain store. Core bootstraps and verifies ancillary keys without replacing initialized state;
its returned chat session owns registry and chat locks through the actual blocking operation.
Foreground chat calls enqueue in main-actor admission order on a serial IO queue. An admitted
write runs to completion even if its initiating task is cancelled, so a subsequent foreground read
observes the committed result. Background work still coordinates through the existing chat lock.
Foreground mail receipt signals a feed change even if the chat or liked-you list cannot refresh.
The received-views screen uses that signal to reread its own local history.
Swift does not generate or write `device.key` or `chat-state.key`. Do not acquire another identity
lease around chat bootstrap. Nonescaping profile draft, visibility, hide/withdraw, publication checks
and photo-download policy reads use the opaque native identity operation through actual completion.
The iOS photo-download control expands three actions in the scrollable settings form and marks
the stored policy with a checkmark. Selecting an action collapses the choices.
Shared Rust transactions serialize draft updates, legacy import, and publication completion.
Path-only network reads/writes require the
expected Peer ID and the same native operation. Proof workers use `ProfileSolve.for_slot`; each
actual step reacquires protection and cannot recreate a removed identity, while idle proof handles
do not prevent switching or removal. Peer-photo cache preparation now runs on native IO, with one
shared pending preparation per exact slot and Peer ID. Readers await that preparation; identity
changes retire its presentation owner, clear the old cache and ignore late completion. Fetch/decode
results cannot refresh a successor identity. The peer gallery decodes thumbnails and profile
originals through Rust on its blocking queue. The iOS RGBA renderer checks dimensions and exact
byte count before handing a frame to Core Graphics. Search-screen selection compares slot and Peer ID;
each submission has a distinct presentation ticket. Root identity changes retire pending search
results and announcements immediately, while admitted native work finishes normally. Search-worker
construction is deferred to actual query IO rather than screen composition. Cancel/retry and old
screen actions cannot replace a newer ticket. Search and photo workers now use `ProfileSearcher.for_slot`
with the same application registry and expected Peer ID. Keyless `search_slot` and `contact_names_slot`
obtain their own actual admission; do not wrap them in another identity lease. Mutual-draft reads
complete and release their scope before a search begins. Own-photo listing and mutation retain the
native identity operation through the write and all resulting preview reads.
Image decoding/encoding finishes on native IO before admission. The editor admits one photo operation at a time
and drops results from cancelled list reads. Presentation ownership of editor callbacks remains
a separate acceptance requirement.
The reserved `active-profile` value `none\n` means the user explicitly left no identity selected.
Unlike an absent pointer, it opens the picker even if exactly one ready slot survives; an empty
store still shows setup unless a legacy Keychain item is stranded. This marker is reserved for
active-slot removal and is never interpreted as a UUID.

Removal is an explicit, confirmed action for a nonlegacy slot. The UI shows the
Peer ID and whether this is its last local copy. Mark `deleting` before removing
the slot's Keychain item; verify that the item is gone, then remove the wrapped
key and slot metadata. If cleanup stops, keep the `deleting` slot visible for
recovery. Refuse removal of a damaged slot and of the legacy slot until a
separate migration flow exists. Removing the active slot returns to the picker;
it never selects another identity silently. Published network data may remain.

`PlatformKeyStore.eraseWrappingKey(forSlot:)` deletes and verifies only one UUID account.
`IdentitySlotStore.remove(_:confirming:)` delegates to the core under its slot lock: it checks
the ready slot's Peer ID against the confirmation, refuses unknown or nonregular slot content,
writes the tombstone, records no selection when the removed slot was active or the picker had no
selection, erases the slot's Keychain item, and removes validated owned payloads using the shared
allowlist in the [native registry contract](../architecture/ffi-design.md), before removing the
tombstone. A retry can finish after the Keychain item or
directory has gone; if the item still exists, it must open and match the confirmed Peer ID again.
The core verifies Keychain absence itself after the erase call, including when an injected
erase operation is used by tests. iOS Settings now show the selected UUID's Peer ID,
backup warning and a second destructive confirmation before calling this operation. A shared
native test reopens a surviving Peer ID and its active/draft network files after another slot is
removed.

The iOS profile editor and preview now use the identity-bound Rust `client.db` draft in the
selected UUID slot (or the legacy root). An existing `profile-draft.json` is imported only if the
Rust draft is absent. On first read, an older root `profile-draft-<Peer ID>.json` is decoded and
copied into the selected slot if no slot JSON exists, then imported to Rust. Both JSON files remain
untouched after migration; later edits write only to `client.db`, so switching identities cannot
overwrite another draft.
The Rust FFI draft load/save API can now open a `client.db` in the same slot with the reopened
`IdentityKey`. It checks the database's identity binding, validates optional birth parts and
nonzero scale codes, and preserves stored publication version and proof-work progress when
editing.
The shared Swift Rust draft adapter prefers an existing `client.db` draft. If none exists, it
loads the current slot JSON (including the older Peer-ID-named root copy), validates the exact
editable values and copies them into `client.db`. It leaves both JSON files intact, including after
failed validation or storage, so migration can be retried. The editor and preview use this adapter
on a serial native IO queue for editor reads, saves, photo changes and publication. Reopening
queues its initial reads after writes already admitted by the previous opening. Corrupted
data blocks the editor rather than replacing it. The editor keys its initial read by slot and Peer ID,
and drops results from cancelled reads. A new draft load retires the prior save's presentation
ticket while the admitted write finishes. Starting a save clears publication confirmations and
invalidates pending eligibility results. Changing the draft cancels active proof preparation,
including a worker still opening. Proof controls are keyed by slot and Peer ID. Closing them
cancels proof work, and only the current opening can apply proof or publication results to the
controls and their busy state. An admitted publication continues after closing. Returning from a
nested picker preserves edits. Starting a photo write clears publication confirmations and holds
proof preparation until the write completes. A recreated photo section reads committed rows once
the write is done.
The new Rust `ProfilePublisher` takes this selected identity folder and uses only its activated
network settings to find a node. A draft network is never used for publication. Connection
preparation does not alter the profile draft. Swift `RustBridge.publishProfile` reopens the
selected key, verifies its Peer ID, and calls the Rust publisher off the UI thread. The call
requires a solved proof and fresh 18+ attestation; it returns only after signed readback matches,
and failures leave the draft for retry. The iOS editor now drives this call after its saved proof
is solved and renders the verified readback in the profile form.
Confirmed slot removal recognizes and removes its `profile-draft.json` alongside the wrapped
key and network files; the old root copy remains untouched.

A valid regular `profiles/<uuid>.deleting` file containing exactly `deleting\n` now keeps that
candidate visible as deleting even after its slot directory is partly or fully gone. Malformed
files and symlinks are ignored. A UUID with any tombstone file is never reused during creation.

## Choice and trade-offs

Per-slot Keychain items make removal independent and allow a missing wrapping
key to affect one profile. They add Keychain operations and more recovery cases.
Reusing today's shared item would be simpler, but all profile blobs would depend
on one item and deleting one profile could not revoke its wrapping key. The
per-slot design is therefore the safer fit for independent identities.

Explicit first creation adds one user step and requires existing first-launch
UI tests to change. It avoids the current `identity()` behavior that generates
a new key whenever the file is absent. Automatic creation with a marker would
keep that interaction, but an old install that lost both its key and marker
would still look fresh. The implementation must never treat an unreadable slot
as fresh.

The current device-only Keychain item and excluded app directory do not form a
portable backup. Copying only `profiles/<slot>/` to another device cannot
restore the identity. A separately designed explicit export and import flow is
needed for portable recovery; the slot implementation must not claim one. It
must not overwrite an existing slot during any future import.

## Verification for implementation

1. Upgrade a root identity and confirm the same Peer ID after selection and
   restart, including a temporarily unavailable Keychain.
2. Create two UUID slots, switch and restart; each retains its own Peer ID and
   profile draft. A pending slot and a corrupt active pointer remain recoverable.
3. Remove one slot after confirmation; the other still opens. Interrupt cleanup
   after `deleting` and check that Retry does not generate a key.
4. Check directory and Keychain account collisions, missing files, malformed
   markers and unwrap errors. No failure path changes another slot.

Shared iOS unit tests exercise independent per-slot Keychain accounts, cross-account
unwrap failure, the legacy account and an absent account that stays absent after unwrap.
The shared start screen creates and selects a UUID slot only after Create is pressed.
It offers Settings only after the active network has loaded, since the setup form then replaces
the start layout and would drop a Settings page opened earlier.
The native iOS launch tests use isolated slot roots and legacy Keychain
accounts, and check first creation, picker selection, confirmed removal and stable Peer IDs after
relaunch. Shared unit tests cover deleting tombstones, retry and survivor network isolation.
An isolated debug UI fixture checks that an unreadable wrapped key is unavailable in Settings
and shows recovery after restart without offering implicit replacement. `IdentityRecoveryTests`
seeds the isolated root through `--ui-test-identity-fixture=` before the first resolve: a legacy
root identity and a malformed pointer over a sole slot keep their Peer ID across a relaunch, and a
missing slot key, a missing legacy key and a pending slot stay in recovery without offering Create.
The fixture exists only in DEBUG builds and needs `--ui-test-slot-root=`, so it never reaches the
real root. A temporarily locked Keychain has no UI fixture: a test cannot lock it on demand.
Unit tests verify that a corrupt wrapped key cannot change the selected pointer, and that losing
the selected Keychain item yields unavailable recovery without creating another key.
