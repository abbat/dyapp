# Push notifications

Push is planned and disabled in the current clients. It is an optional wake hint, never a message
transport: ordinary foreground/background synchronization remains authoritative and a provider
failure cannot prevent app use. The payload contract is in
[Privacy](../security/privacy.md#planned-push-payload-contract).

## Initial provider decision

OneSignal is the initial provider adapter for Android and iOS. Native Desktop keeps the no-push
fallback until a desktop wake adapter is separately approved and implemented.

| Option | Benefit | Cost or limit |
|---|---|---|
| OneSignal (selected) | Existing Android/iOS/web route and the shortest implementation path for the first adapter. | Centralized token/timing metadata and SDK dependency; quota, price and terms can change. |
| Self-hosted ntfy/UnifiedPush | Decentralized Android distribution and low operating cost. | Requires a distributor/user setup; iOS still needs an APNs gateway. |
| Matrix Push Gateway | Self-hostable APNs/FCM bridge. | Another service, credentials and operational failure domain before the client contract is proven. |
| No push | No provider metadata or dependency. | Notifications require the app's own foreground/background synchronization. |

The original estimate of roughly 10,000 free device subscriptions is obsolete. The
[official pricing](https://onesignal.com/pricing), checked on 2026-12-29, lists free mobile push
for organizations up to 1,000 monthly active users; Growth starts at $19/month plus $0.012 per
monthly active user. Production enablement must recheck current terms rather than treating these
figures as permanent.

Review the provider at 800 monthly active users, before any paid enablement, after a material terms
or privacy change, after sustained wake-delivery failure, or when self-hosting becomes a product
requirement. A review does not mandate migration; it compares the same four options using current
cost, reliability and operating evidence.

## Provider-neutral contract

The future adapter boundary is per app installation, not per dyapp identity. It exposes
`register`, `update`, `disable` and `switch`; product code does not call provider SDKs directly.
Provider identifiers are stable lowercase ASCII such as `onesignal`. Registration records contain
only the provider ID, provider installation/token state and synchronization metadata needed to
retry or disable that registration. They contain no dyapp Peer ID or social graph.

- Push starts only after an explicit opt-in and the OS notification permission flow. OS permission
  alone does not register a provider.
- `register` initializes the selected adapter and stores its token only for this installation.
  Initialization, permission or registration failure leaves push disabled and foreground sync usable.
- `update` replaces a rotated token upstream and locally. A stale local token is never treated as
  proof of current upstream registration.
- `disable` requests upstream token invalidation/removal where supported, then clears local enabled
  state. An ordinary opt-out keeps a bounded pending-disable record after upstream failure so the
  next pass can retry; it never blocks app use.
- Identity switching clears active provider state and may retain that pending-disable record for
  retry. Local reset makes one best-effort disable attempt, then erases all provider/token state,
  including pending retries; an unreachable provider cannot be guaranteed to invalidate remotely.
  A later opt-in creates fresh state; identities are never linked through a shared provider identifier.
- Every client exposes an off control, including platforms whose only behavior is the no-push
  fallback. Disabling push does not disable ordinary notices while the app is running.

## Switch and migration

A provider switch names the destination and its privacy trade-off and requires informed
confirmation. The client disables the old provider, clears its token, then registers the new one.
An old-provider disable failure stops the sequence before new registration and retains only the
pending-disable record needed to retry. Any failure leaves the installation in
push-off/foreground-sync state; it must not silently retain two active providers or report a
successful switch.

Migration code keys persisted state by provider ID and installation, ignores unknown optional
fields, and refuses a registration whose provider ID does not match the active adapter. Existing
message storage and node configuration are untouched. Provider credentials come from the release
or operator secret channel, never the repository or notification payload.

## Why

A narrow adapter keeps provider outage and migration outside message delivery. Disabling the old
provider before registration favors a clear consent and metadata boundary over uninterrupted wake
delivery; the accepted cost is a possible wake gap during switching. Automatic registration for
every device is rejected because it would create provider metadata before consent and make opt-out
and provider migration ambiguous.

## Verification

The implementation tasks must cover opt-in/opt-out, token rotation, disable retry, identity switch
and reset, failed initialization, provider mismatch and switch rollback on Android and iOS, plus
the no-push/off fallback on Linux, Windows and macOS. Payload tests reject every app-defined data
field. Real APNs/FCM delivery and upstream invalidation require hosted credentials and native
acceptance; source tests alone do not establish them.
