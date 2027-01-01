# Message reactions contract

Status: accepted. The tag-17 body codec, atomic store, authenticated Session/FFI submission and
Desktop and Android picker/aggregates/reactor disclosure are implemented. Unread chat preview and
notification policy are integrated; native acceptance remains pending.

## Scope and inventory

A reaction is one Unicode emoji from this fixed, client-bundled inventory:

| Emoji | English accessible name | Russian accessible name |
| --- | --- | --- |
| 👍 | Thumbs up | Палец вверх |
| ❤️ | Red heart | Красное сердце |
| 😂 | Face with tears of joy | Лицо со слезами радости |
| 😮 | Face with open mouth | Лицо с открытым ртом |
| 😢 | Crying face | Плачущее лицо |
| 🙏 | Folded hands | Сложенные руки |

`❤️` is exactly `U+2764 U+FE0F`; the other entries use their displayed Unicode code points without
variation selectors. Alternate or normalized-away sequences are not valid reaction values.

The inventory is ordered as shown everywhere. Users may add several different reactions to one
message and remove each of their own reactions independently. One user has at most one active row
per emoji per message. There are no custom or animated emoji, sticker reactions, paid reactions,
reaction-only groups, or recent-emoji synchronization between devices. A local recent-emoji list is
only a picker convenience and never leaves the device.

Reactions apply to text, photo and sticker messages in pair and metadata groups. Message authorship,
group and logical ID identify the target; edited text keeps that identity. Reactions cannot be added
to a deleted or missing target.

## Identity, operations and convergence

The target key is `(group_id, author, message_id)`. A reaction row adds `(reactor, emoji)`. Each add
and removal is a separate signed operation containing:

- domain `dyapp/reaction/v1`;
- target key, operation ID (16 bytes), reactor Peer ID and sending device public key (32 bytes);
- emoji as 1–64 UTF-8 bytes, restricted to the inventory above;
- `removed` boolean and the shared hybrid logical clock (HLC) value.

The `(reactor, emoji)` current value is last-writer-wins by `(HLC, sending device, operation ID), not
arrival time or wall time. Re-adding after a removal needs a newer operation. Every device of one
identity maps to the same reactor, so another own device does not create a second reaction or unread
item.

A receiver deduplicates `operation_id` and rejects the same ID with different bytes. Tombstones keep
older add operations from reviving a removed reaction. A missing target retains at most the shared
bounded set of early operations until its original arrives; the message edit/delete resolver leaves
tag-17 rows pending for the reaction resolver. A deleted target drops the operation without
recreating the target or its reactions. Existing `chat_reactions` triggers already remove reactions
on message deletion, media deletion and Clear chat; replay after those deletions has no effect.

The current schema already fits this contract: target key, reactor, emoji, HLC, device, operation ID,
removal tombstone, local unread and delivery state. `reaction_recents` is local-only. No migration is
planned for development-only databases; unsupported versions still fail closed.

## Transport and validation

Reactions use the authenticated MLS interaction path and its `signal` class. `Session` validates the
actor's current group membership and device certificate before applying an operation. Delivery uses
the existing durable personal-mailbox outbox and exact signed bytes, with no second envelope wrapper,
reaction-specific bootstrap table, public index or new wake-up transport. Nodes relay only the
existing encrypted mailbox payload within their ordinary retention; they do not receive plaintext
reactions, target IDs or a reaction history API.

Both endpoints reject malformed or non-canonical bodies, unknown emoji, invalid IDs, stale actors,
oversized input, conflicting replay and deleted targets before mutation. A failed local validation
stages nothing. A committed operation persists its outbox bytes before any network result, so retry
and restart reuse the same operation and cannot duplicate a reaction.

Delivery state is local operational status only. It never claims that another device read a message
or reaction. A queued reaction remains visibly pending in presentation; a failed pre-commit does not
appear in the aggregate.

## Storage, deletion and privacy

The local reaction table and recent-emoji table are plaintext in the same identity-owned SQLite
store as message history. Group members can see the reactor and emoji; search results and public
profiles expose neither. Mailbox nodes and network observers see only the metadata they already see
for an encrypted interaction: destination mailbox, timing, payload size and retry pattern.

Clear chat and message/media deletion remove local reaction rows through the existing triggers.
Remote deletion and remote storage erasure remain best-effort: this contract does not promise that a
node, a removed member or a recipient deletes already delivered history.

Reaction notifications follow the existing generic chat notification policy, including block and
mute. Only a new reaction from another identity on the local user's own message creates one unread
item. Reactions on another person's message and operations from another own device create none.
Opening a pair chat uses the existing `mark_chat_read` path to clear that unread state. For a
standalone group, Store and Session expose `mark_group_reactions_read(group_id)`: it clears only
that group's reaction flags, sends no receipt and rejects an unknown group. Desktop invokes it after
presenting the visible current group and retries when a hidden group becomes visible. Android invokes
the same transition through `GroupFeed` only for the current successful snapshot; failed or stale
snapshots do not clear unread state. iOS uses the same `GroupFeed` transition with its owner and
context guards. No separate push provider, lock-screen content or wake path is introduced.

## UI rules (approval required)

- Hover or a context-menu action on Desktop and long-press on mobile opens the fixed reaction picker.
- The picker shows the inventory above, highlights the current user's active reactions and lets one
  tap toggle one of them. Different reactions can coexist; tapping one never removes another.
- The message footer groups counts by emoji in inventory order, not by count or arrival. It shows
  `emoji + count` under the message contour. Expanding an item shows the reactors' display names, or
  short Peer IDs when no name is available.
- Desktop uses hover and an accessible context menu; Android and iOS use a long-press bottom sheet.
  Touch targets are at least 48 CSS px on mobile, keyboard focus is visible, and all controls work
  with accessibility text sizes without clipping the message or composer.
- Accessible actions say Add or Remove plus the localized emoji name. Aggregate labels announce the
  emoji name, count and reactor list. They never reuse the match-making Like wording.
- A committed pending operation is marked pending. Failures use a generic localized error and keep
  the message/composer draft. A stale response cannot paint another identity, group, message or
  picker opening.
- English and Russian use the same inventory, accessible names, states and validation. Dynamic Type
  and 200% text are acceptance cases on every client.

## Image and emoji source decision

Only the Unicode sequences bundled in the client are accepted. There are no downloaded images,
custom image files, animated assets, sticker-pack imports, remote previews or platform emoji parsers
in the reaction protocol. UI may render the native text glyph; no image decoding or network fetch is
needed.

**Why.** A bounded text inventory gives canonical wire bytes, deterministic aggregation, small
payloads and accessible labels without a second media trust boundary. User-defined or animated emoji
would add canonicalization, image validation, storage, network cost and moderation work with no
requirement for them in this release.

**Alternatives.** Native image rendering is platform-specific and does not change the canonical
bytes; it is cheaper than adding an asset pipeline but may vary in appearance. Remote or custom
images would be richer but introduce privacy, validation and fetch failure cases, so they remain out
of scope. `docs/security/untrusted-inputs.csv` needs no image decoder entry for this text-only
contract.

## Client stages and acceptance

The parent epic remains split into the existing finite beads; each implementation commit stays below
the project's batch limit or carries an approved exception.

1. **Body codec (`.2`).** Canonical encode/decode, inventory validation, replay/conflict rejection,
   boundary fixtures and a fuzz target. Unknown fields and trailing bytes fail closed.
2. **Store (`.3`).** Atomic apply, LWW, replay, tombstones, target deletion, local unread, recents and
   restart coverage. Existing triggers must pass before new reaction APIs are enabled.
3. **Session/FFI (`.4`).** Authenticated actor/device admission, exact durable outbox, retry, stale
   state, queued delivery and no second wrapper. Native two-client plus own-device convergence tests.
4. **Prototype (`.5`).** Maintainer-approved picker, aggregates, reactor disclosure, focus, long
   labels, EN/RU and reflow evidence before production UI.
5. **Desktop (`.6`).** Hover/context-menu picker, keyboard access, pending state, stale-opening guard,
   native Linux two-client loopback and applicable Windows/macOS regressions.
6. **Android (`.7`).** Long-press sheet, accessibility targets, stale-opening guard and real two-peer
   instrumentation with restart and replay.
7. **iOS (`.8`, P3).** The same interaction only after its separate activation approval: Dynamic
   Type, VoiceOver, stale-opening guard and real XCTest coverage.
8. **Docs (`.9`).** Update this contract to actual behavior, `docs/security/privacy.md`,
   `docs/manuals/privacy.md`, affected client manuals and the testing inventory. Planned statements
   must be removed when behavior lands.

Final acceptance requires two clients to add and remove several reactions in any delivery order and
see the same state after restart, including each user's second device. Delete and Clear chat remove
reactions permanently. One foreign reaction creates exactly one policy-compliant unread item, which
opening clears. Codec/fuzz, malformed-body, replay, accessibility and every affected native CI job
must pass.

## Approval

The maintainer approved the six-emoji inventory, LWW/tombstone rules, interaction/outbox reuse,
notification/unread rule, fixed picker/aggregation/reactor disclosure and the no-custom-images ADR
on 2026-12-31. Keep this document and the implementation beads aligned rather than adding hidden
features or a second delivery channel.
