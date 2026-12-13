# First client release scenarios

This is the acceptance map for the v0.0.1 client shells on Android, iOS, Linux, Windows and macOS.
A journey is complete only for the client and evidence explicitly named by its tests. Protocol
readiness does not imply UI readiness, and a passing build does not imply that the journey was
exercised. Platform-specific controls and states live in [desktop screens](../design/desktop-screens.md)
and [mobile screens](../design/mobile-screens.md); native evidence is described in
[UI testing](../testing/ui-testing.md).

Tiers: **T0** means required for v0.0.1. **Later** means documented future scope, not a release
acceptance criterion. Fields identify the data the user must see or enter, not an implementation
schema. Every journey requires EN/RU copy, bounded operations, owner-isolated state and a named
readiness/completion signal with a failure deadline.

## Journey inventory

| ID | Steps and fields | Failure paths and T0 acceptance | Dependencies |
|---|---|---|---|
| S0: Runtime and entry | Launch the app, reopen the existing state or explicitly create an identity. Show identity-loss warning, storage choice where supported, and Create. | Unreadable storage shows a retryable error and never replaces a key. Create produces exactly one identity; reopening preserves it. No network or profile data is requested before creation. | S1 |
| S1: Onboarding and identity lifecycle | Select, create or switch identity; inspect Peer ID and storage state; remove only after review. | Wrong store, unreadable key, failed removal and cancelled removal preserve the old identity. Active identity survives restart and switch never copies draft/network state. | S0, S10 |
| S2: Network connection | Edit ordered bootstrap rows and optional network name, save draft, check, optionally cancel/retry, then continue after a compatible result. | Empty/malformed/duplicate rows identify the field. Wrong peer/network, unreachable and cancelled checks keep the previous active configuration and edited draft. Only the checked draft activates. | S1, S10 |
| S3: Public profile and photos | Edit profile fields and photos, preview, save, confirm adulthood and disclosure, then publish or hide. | Invalid input, failed save/proof/publication, cancellation and stale confirmation preserve edits and never publish. Signed readback matches the accepted draft. | S1, S2, S4, S10 |
| S4: Device directory and KeyPackages | Link another device, review the code, publish the device set and confirm acknowledgement on the other device. | Invalid/expired code, wrong owner, revocation and lost connection never bind a device. KeyPackages and device listings survive restart and are not confused with the identity key. | S1, S2, S10 |
| S5: Search and found profile | Search published profiles with filters and pagination, open a result, inspect fields and available actions. | Empty, malformed, forged, partial and timed-out responses show an actionable state and never replace current rows. Cancellation cannot overwrite a successor search. | S2, S3, S10 |
| S6: Like and match | Like a found profile, receive a reciprocal like and open the resulting match. | Duplicate, stale or wrong-owner signals do not create a match. An unreciprocated like creates no chat; reciprocal intent creates exactly one match. | S5, S7 |
| S7: Introduction and message requests | Send an introduction, inspect incoming requests, accept, decline or reply within the first-message limit. | Wrong recipient, expired request, refusal and over-limit text are reported without creating a conversation. A declined request stays declined. | S6, S8 |
| S8: Chat operations | Open a conversation, send and receive text/photos/stickers, edit/delete own text, forward content, and inspect delivery state. | Blocked/cleared/removed peers, stale callbacks, failed media and lost connection prevent unintended writes. Peer state and exact message identity remain correct after restart. | S7, S4, S10 |
| S9: Block, verify, unmatch, withdraw and local reset | Block/unblock, compare safety data and explicitly verify/unverify, remove a match, hide a profile, or clear local conversation state. | Viewing/scanning never verifies automatically. Changed devices invalidate marks and require acknowledgement. Block/Clear controls constrain later callbacks; Cancel and local reset do not rewrite history unintentionally. | S5, S8, S4, S10 |
| S10: Return visit | Relaunch, reselect the identity and resume profile, search, chats, network and privacy controls. | Interrupted operations never replay into a successor identity. Persisted state, pending work and warnings are restored without duplicate send or navigation. | S0–S9 |
| S11: Attachments and sticker packs | **Later expansion.** Rich attachment policies, retained originals and pack exchange beyond the accepted T0 media slices. | T0 already checks valid/invalid TAR and real photo/sticker delivery. Additional archive types, size classes or background downloads must not be claimed from this inventory. | S8, S10 |
| S12: Second device | **Later expansion.** A second independently owned client joins, exchanges state and revokes safely. | Duplicate listings, stale revocation and owner mismatch are not T0 acceptance. Device acknowledgement and identity continuity remain mandatory prerequisites. | S4, S10 |
| S13: Calls and video | **Later expansion.** Start, answer, control and finish a call with camera/microphone policy evidence. | Unsupported media, denied permission and interrupted calls are outside T0. No call button or successful WebRTC session is implied by the client shell. | S2, S4 |
| S14: Settings, privacy and accessibility | Change appearance, language, notifications, read receipts, media cache, app lock and privacy controls; inspect version and recovery guidance. | Invalid/unconfirmed writes preserve old settings. EN/RU enlarged-text states remain readable and actionable; lockout and restored preferences behave after restart. | S1, S10 |

## Dependency graph

The graph is protocol/data dependency, not a mandate that every screen use the same visual order.
Search reading depends on a reachable node, not on the user publishing a profile. Matching depends on
private intent and the counterparty, not on a successful public-profile view alone.

```mermaid
flowchart TD
  S0[S0 Runtime] --> S1[Identity lifecycle]
  S1 --> S2[Network]
  S1 --> S10[Return visit]
  S2 --> S3[Profile and photos]
  S2 --> S5[Search]
  S3 --> S5
  S4[Device directory and KeyPackages] --> S3
  S4 --> S8[Chat operations]
  S4 --> S9[Safety and removal]
  S5 --> S6[Like and match]
  S6 --> S7[Introduction]
  S7 --> S8
  S8 --> S9
  S9 --> S10
  S8 --> S10
  S3 --> S10
  S4 --> S10
  S10 --> S11[Attachments: later]
  S4 --> S12[Second device: later]
  S2 --> S13[Calls and video: later]
  S1 --> S14[Settings, privacy and accessibility]
  S10 --> S14
```

## Acceptance evidence

Each T0 journey needs a deterministic unit/native journey for its actual client plus failure and
restart cases named above. Shared Rust policy and UniFFI are reused before platform UI code; Swift
and Kotlin own presentation and required OS adapters. Tests use current geometry, actual locale and
native text-size evidence, never sleeps or guessed coordinates. Native Android, iOS, Linux, Windows
and macOS jobs supply source-bound results. A different platform may use a different navigation
pattern, but it may not drop the failure path, owner boundary or observable outcome of a T0 row.
Later rows are design intent only and must not create a release blocker merely by being unimplemented.
