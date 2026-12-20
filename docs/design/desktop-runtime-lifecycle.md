# Desktop identity runtime lifecycle

The Linux, Windows and macOS Tauri shell runs Store and network commands against a copied identity
and slot path. [The current ownership audit](../architecture/ffi-design.md#current-desktop-runtime-ownership)
records the gap: identity-bound network, profile, search, privacy, chat, safety and usage
commands now keep their admission lease through their work. The verified profile cache and
seed-check cancellation handle are process-wide. Each profile solve has its own cancellation
token. Identity selection now closes admission, signals the current profile solve and seed check
to cancel, drains held leases off the UI thread, opens the target slot before changing the
persistent selection, and commits the new identity to one gate.
Startup, creation and removal also use that gate. On a failed create or removal, the gate
reopens the persisted selection or previous slot; it never silently opens another slot. If that
slot cannot reopen, the gate admits no identity until the user retries or reloads. Profile solves
and seed checks that register after the transition signal probe the gate and cancel themselves.
After the old leases drain, identity transitions clear verified profiles and the last successful
network check before admitting work for the new identity. A successful network activation consumes
the check and advances its epoch; a late check from the prior epoch cannot authorize activation.
Network activation also saves the active settings and, when they differ from the previous active
settings, clears verified profiles and advances the profile-cache epoch under one cache lock. A
repeat activation of the same settings retains the cache. Search and chat work captures that
epoch before loading network settings and does not cache a result after activation changes it.
The WebView advances an identity generation when a transition starts. Its identity renderer,
Search and Chats discard late responses after the generation changes. A
[catch-up pass](client-local-storage.md#catch-up-runtime) runs in a runtime thread and stops
before the next mailbox page once a transition starts, which bounds how long its lease delays
the switch. Its page notification carries no chat data, so the page re-reads rows for its
current identity, and a refresh that started under an old identity discards its rows. A failed
pass still redraws the list from the local projection, because the failure can follow a commit,
such as a lost ACK; the committed message then appears once and the next pass retries the ACK.
Viewed-peer likes, block, safety-number, QR and
camera, profile load/save, publish and hide callbacks also discard old completions. Profile
search-wait, publish-elapsed, usage and traffic timers stop at an identity transition; late
results do not repaint the new editor, storage card or status bar. Privacy Settings load and
save callbacks and blocked-peer list, unblock and revocation callbacks also ignore old
completions, including errors. Settings identity inventory loads also ignore late results
and errors. Node Settings load/save callbacks discard old status, form and busy updates. Tray
Settings responses, removal-dialog preparation and withdrawal before removal also ignore old
UI generations. Launch connection status and follow-up dial also check the generation and
connection-run token. Network form loads, draft-save errors, check results, activation and node
follow-up ignore old generations as well. A newly shown identity resets inherited network-check
busy controls; stale checks cannot release controls owned by the new identity. Other async
callback guards remain planned.
An identity transition also stops an active safety camera stream immediately, before the new
identity state renders; a camera capture still pending is stopped when it resolves.
Generic Copy callbacks check the generation before writing or repainting the source and button;
their reset timer also checks it. Sensitive clipboard expiry still clears an old copied number
when its timer fires. Place suggestions require the same generation, input text and country
before updating shared option IDs or validity.

## Required behavior

- A command holds an active-slot lease from selecting its identity until its Store and network
  work, including its blocking thread, has finished. The lease carries the slot ID, identity,
  directory and generation. New commands cannot acquire the old slot once a switch or removal
  begins. A command must not be force-aborted after it mutates MLS state or SQLite; it finishes
  or cooperatively cancels and reaches a safe commit/rollback boundary.
- Switching marks the runtime as transitioning, cancels the active profile puzzle and network
  check, waits off the UI thread for old leases to finish, then opens the selected slot
  while preserving the independent installation node. Only after that does it replace
  the active identity, clear the profile cache, and allow new leases. A failed selection either retains the old active slot if no
  persistent selection changed, or shows the existing recovery state; it never silently opens
  an unrelated identity.
- Removal uses the same exclusive transition before deleting any slot files. It verifies that
  the requested slot and confirmed Peer ID still match, drains operations for that slot, then
  calls the slot removal path. A failed removal reopens only the persisted selection, or leaves
  nothing open when that slot is gone. The page then shows the storage error with Retry, which
  rereads the identity state and renders it; a failed switch or creation takes the same way back.
  Profile creation, selection, linking, removal and recovery never stop or reconfigure the
  installation node. Only explicit node/network configuration changes or application exit do so
  ([embedded node](#why-the-desktop-node-runs-in-the-app)).
- A cache entry or completion belongs to one slot and active network. Clearing the cache after
  the drain is sufficient for the first implementation; later concurrent slots may use a keyed
  cache. Activating a different network invalidates the old verified profile cache too.
- The WebView increments an identity generation when it changes the active identity. Async
  search, profile and Chats callbacks check the generation before changing the page, so a
  response that completed just before the switch cannot paint the new identity's screen.
  Background timers may retry after the transition, but cannot keep the old slot alive.

The switch may wait for a slow request. The UI must show that it is switching and keep the
current identity visible until the transition completes or reports an error. Network operations
need finite deadlines and cancellation checks; the transition must not abandon a blocking
worker that holds a Store transaction.

## Why the desktop node runs in the app

The desktop app and `dyappd` use the same library startup path. An in-process task can
contribute store and search capacity while the windowed app runs, with no second daemon or
platform bridge. It increases the desktop binary size and can disappear whenever the user exits,
so replication still has to tolerate churn. Mobile apps stay light because they have limited
background time and battery. Dedicated nodes handle media and TURN.

The embedded node is installation-scoped. It owns a key and stores under `node/` and an
independent saved network under `node-config/network`. Keep the stores' distinct `node/network`
binding marker in the bootstrap format. Profile transitions leave the node running. Startup
restores its saved settings before opening an identity. On exit or restart, the embedded node stops
serving and shuts down its own Tokio runtime while retaining the storage lock. Shutdown cancels
async workers and waits for started blocking work before closing the stores. That includes work
holding the search index, so the next start can reopen it. Node settings and status work without
an open identity. Owning the runtime covers tasks started indirectly by the shared node library
without requiring the desktop shell to track each worker.

In Linux smoke tests, keep the external daemon fixture in `fixture-node/` so `node/` stays
owned by the embedded node. Write network-setting fixtures as exact LF bytes on every platform.
Python text writes can produce CRLF on Windows, which the network-settings decoder rejects.

## Window calls and session locks

Release the `Sessions` lock before calling Tauri window APIs such as `is_focused`.
Window operations can wait for the UI thread, which also runs synchronous commands.

## Desktop command modules

The embedded desktop node belongs to the installation, not an identity: `node.json` and `node/`
live at the app-config root. Profile transitions must not stop or apply it. Snapshot the active
network only for explicit node settings/network activation, release the identity lease before
node work, and preserve `node-config/network` for startup without an account. See the
[embedded node contract](#why-the-desktop-node-runs-in-the-app).
Bootstrap reserves `node/network` for its raw storage-binding marker; seed-list configuration
must use the separate `node-config/` directory. Network-setting wire fixtures must write exact LF
bytes: Python text writes translate to CRLF on Windows, which the strict decoder rejects.

Windows links the same node library; it ships no separate daemon. Filesystem capacity queries
belong in bootstrap's safe `storage::free` API (Unix statvfs, Windows caller-quota-aware
GetDiskFreeSpaceExW), keeping unsafe code outside native desktop crates. In Linux smoke, the
external daemon fixture uses `fixture-node/`, reserving installation `node/` for the embedded node.

When moving a Tauri command, update its ordinary Rust callers and its command registration.
For modules loaded with `#[path]`, give nested file modules explicit paths when their sources
live in a subdirectory. This includes `#[cfg(test)]` modules. The root quality build excludes the
native desktop crates, so verify their module resolution with native CI or a focused compiler fixture.

## Tauri IPC payloads

On Linux the WebView uses `postMessage` for Tauri IPC. Send binary input as a JSON
byte array (`Array.from`), as the `scan_contact_qr` caller does.

## Implementation checkpoints

1. Add one runtime gate around all identity-bound Tauri commands, including the network,
   profile, search, privacy, usage and chat commands. A lease is held across an async
   call and its blocking child. A transition closes admission before waiting for leases; do
   not hold the gate mutex while awaiting a worker. Use one generation for each active slot.
2. Move the profile-solve and network-check cancellation handles into the active generation;
   cancel and drain them on transition. Keep the MLS `Sessions` mutex to serialize concurrent
   commands *within* one slot. Keep installation node work outside this identity transition:
   explicit node configuration snapshots the selected network under a short identity lease and
   releases that lease before node work; startup and exit use the installation lifecycle.
3. Clear the verified profile cache on switch and network activation, and guard WebView result
   rendering by generation. The first implementation may use one cache because only one slot
   is active at a time.
4. Add deterministic tests with paused operations: start a command on A, request a switch to B,
   assert B cannot become active until A commits or rolls back, then assert B sees only B's
   Store and cache. Repeat with removal; a blocked worker must finish before files are removed.
   Test a late A UI completion after B renders, and failure/recovery during selection.

## Choice and trade-offs

| Option | Benefit | Cost or limit |
|---|---|---|
| Admission gate plus drain (chosen) | Covers synchronous, async and blocking commands without moving Store ownership; switching has one observable boundary. | Every identity-bound command must acquire a lease; a slow worker delays switching, so deadlines and cancellation matter. |
| One actor owning every active session | Centralizes ownership and ordering. | Larger rewrite of Tauri commands and harder integration with blocking MLS/SQLite work. |
| Clear only the cache or disable UI buttons | Small local patch. | Background timers and already-running commands can still act on the old slot after a switch. |

This design does not change a wire format or SQLite schema. The shared mobile FFI lifecycle
remains a separate part of the parent client-runtime decision.
