# Online presence

This is the client contract for presence under
[ADR 0012](../decisions/0012-private-p2p-interactions.md): a match can see that the other side
used the app recently, and the user can hide it. Implemented in the Rust client: the wire body
(`Body::Presence` in `rust/client/src/chat.rs`, sent with the signal class), the store rules
(`rust/client/src/store/presence.rs`: audience setting, hourly throttle, drop and expiry rules),
`Session::announce_presence` for the foreground send, the apply on receive and the outbox
expiry. The desktop sends it and shows the mark. Android shows received marks in chat rows and the open
chat heading, refreshing after mailbox passes and hiding marks after a failed read or identity
change. iOS uses the same shared projection in its chat list and open chat heading, and clears
marks on read failure or identity replacement. The unlocked iOS root announces activity when its
scene becomes active or a connected identity opens. Cancellation is checked before opening the
native session and again before staging. iOS Settings exposes the same identity-scoped audience. A failed
read or save requires a fresh read before another change. The picker wraps its save call in a
closure to avoid a Swift 6.1 compiler crash when converting an actor-isolated method reference. The native iOS chats suite checks that
changing the audience to Nobody persists across a process restart and observes a live matched
peer’s activity in the open chat heading. The test returns the app to the foreground and waits
for the peer’s acknowledgement after it reads the app’s authenticated activity mark. Before
sending, the fixture verifies that the same native binding skips the announcement with Nobody. The shared native API exposes explicit foreground announcement and the matches/nobody
setting, using the same core preflight and staging. Android's unlocked identity shell attempts
announcement on RESUMED transitions and identity opening, never recomposition, mail refresh or timers.
Pause, lock or identity replacement cancels queued work; a call waiting for native session admission
checks cancellation again before sending. Already admitted core operations finish with their original
identity lease. Android Privacy exposes matches/nobody radios for this identity on this device.
Unknown state cannot authorize a write; a failed save requires native readback before another choice.
Changing the audience does not itself announce presence.
The common `presence::due_at` preflight avoids opening a node connection when no known chat is
eligible; actual staging still rechecks the audience and hourly throttle. `presence::active_peers_at`
projects fresh authenticated match marks. Both accept local wall time so tests exercise the same
public production functions at controlled boundaries; native adapters use `clock::now_ms`. Client UI must not duplicate
expiry or infer that hiding its own presence hides received marks.

## What a peer learns

Presence is coarse. The app shows **active recently** for a match whose latest presence signal
is at most 2 hours old by the receiver's clock, and nothing otherwise. There is no "online now",
no "last seen" time and no "offline" signal. A peer who keeps the signals can still log their
times, so presence tells an allowed match roughly when the user opens the app, to within the
send throttle below. That is the trade-off the user accepts by leaving presence on.

## Audience

The audience is a local setting of the identity, never published:

| Setting | Effect |
| --- | --- |
| Matches (default) | Send presence to every current match. |
| Nobody | Send nothing. Marks shown by peers expire within 2 hours. |

A match exists only while both latest like states are liked
([private interactions](private-interactions.md#state-and-ordering)), so an unlike or a block stops
presence on the next send. A per-match choice is later work. As with views, there is no
reciprocity: hiding one's own presence does not stop receiving a match's presence.

## Wire

Presence is a chat body with tag `10`: `HLC (8 bytes, big endian)`, nothing else. The sender and
device come from the verified MLS group, like every chat body. It travels as an MLS application
message to each device of the match, short-padded to 256 bytes, in an envelope with
`class = signal`, so a node cannot tell it from a like or a view. A wrong length fails closed and
the envelope is acknowledged without changing state.

## Sending

When the app comes to the foreground, the client sends one presence to each allowed match it has
not sent one to in the last hour. It never sends from the background or on a timer, so presence
follows real use, not a heartbeat. The outbox drops an unsent presence older than 2 hours instead
of retrying it: a late presence is wrong, not merely slow.

The desktop counts launch, opening an identity and window focus as coming to the foreground, and
skips a hidden window. Nothing is sent while a focused window stays in use, so the mark of a user
who keeps one window focused for over 2 hours expires until the next focus. When nothing is due,
the desktop opens no node connection. A failed connection stays silent and retries on the next
focus; a presence already staged waits in the outbox.

The one-hour throttle bounds the cost: a recipient offline for a day with 50 active matches
receives at most 1 200 presence envelopes of about 640 bytes, under half of the default
2 MiB signal quota. The quota evicts the oldest signals first, so a long-offline recipient with
many matches can still lose an old like to presence; the throttle keeps that rare.

## Receiving

The receiver applies the 60-second future-skew guard to the HLC, then keeps only the latest
presence per peer identity. It drops presence from a blocked peer and from a peer that is not a
current match, before observing its HLC. A presence never notifies and never changes likes,
views or chat, and it gets no receipt: the sender never retries it after a node accepts it.
The desktop shows the mark in the Chats row and under the peer in the open chat, and each
background pass redraws them, so a mark goes away within a pass of its 2 hours ending.

## What a node learns

The node holding the recipient's mailbox sees a signal arrive at that mailbox and the sender's IP
address, as for any signal. Bursts of signals to several mailboxes from one address when the app
opens can link those mailboxes to one sender; this is the residual in
[traffic analysis](../security/threat-model.md#traffic-analysis). Sealed sender keeps the
sender's identity out of the envelope.

## Alternatives not taken

- **Direct peer-to-peer liveness:** precise and leaves nothing on nodes, but needs reachability
  between clients that does not exist yet, and reveals each side's IP address to the other.
- **"Last seen" time:** more useful, but turns every match into a usage log at full precision.
- **No presence:** no leak at all; ADR 0012 keeps presence as a user choice instead.
