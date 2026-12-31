# Client update discovery and notifications

Status: the five-target v0.0.1 Pages feed is verified. Android invokes the shared checker on
launch/resume and Check now; Linux About exposes interval controls, Check now and an actionable
inline release notice. No client installs or executes an update. The tagged release workflow collects
per-platform release artifacts with `dyappd` and stages a verified client update feed.
The shared Rust client core provides strict version/cadence/feed helpers in
`rust/client/src/updates.rs`, `updates/feed.rs` and `updates/coordinator.rs`.
Those helpers have no network or storage side effects. `updates::transport::Client`
adds explicitly invoked bounded HTTPS transport; platform controls still do not call it.
`updates::snapshot::Snapshot` validates a bounded local record with cadence, exact feed/ETag cache
and per-target version high-water marks. Candidate rollback is rejected before changing any target;
omitting a target retains its previous mark across encoding/restart. Corrupt or inconsistent records
fail closed, never becoming fresh defaults. Snapshot encoding alone performs no IO.
`updates::storage::LockedState` adds atomic SQLite writes in the private installation root
(`updates.sqlite`) under an independent, nonblocking OS lease (`updates.lock`). The lease spans
admission/HTTP/completion; it never takes a profile, chat or node operation lock. SQLite FULL
synchronization and a single-record transaction keep cache and high-water state together.
Foreign schemas, missing records and corrupt payloads fail closed without repair or truncation.
A save also compares persisted high-water marks inside the transaction, refusing accidental resets.
Initialization obtains one local jitter seed from OS randomness inside the first transaction;
reopening never regenerates it and saves cannot replace it. Randomness failure leaves no partial state.
This seed enters only cadence calculation, never the HTTP request or identity storage.
`updates::checker` connects these components on an IO worker: admission is committed before
fetch, and validated completion is committed before returning a new trusted snapshot. Failed
transport/rollback/clock results retain the prior cache and persist failure backoff; interrupted
requests are counted once on restore. Busy check callers do not start another request. Interval
changes commit immediately in a separate short SQLite transaction during HTTP, without canceling
the request. Admission and completion mutate the latest record atomically, so a completed request
cannot overwrite a newer interval and admission uses the interval already committed by Settings.
The checker tests observe a child process exiting after durable admission without running Drop,
then require successful lease reacquisition and exactly one interrupted-attempt failure. A pipe-EOF
completion signal has a failure deadline; no elapsed sleep establishes process readiness.
`updates::availability` projects only the installed target from a previously successful snapshot:
no cache/success marker is never-checked, a missing target is not-published, and only a numerically
newer target yields a package/source offer with a fixed official release page. Store methods remain
unavailable until an approved pinned listing exists. Native adapters do not compare versions or
construct destinations. Availability/snapshot fixtures are also compiled by strict all-target
analysis: their JSON builders borrow target records that serialization does not consume.
`checker::read_state` reads the same bounded snapshot during an active
request through a short read transaction, without starting HTTP or inventing empty state.
`MobileClientUpdates` exposes metadata reads, immediate interval writes, the separate undismissed
notice and durable exact-version actions through the common native bridge. Its action record
contains committed state and an applied flag; native code neither compares versions nor infers
success. Android's `UpdateNoticeActions` dispatches reads and exact-version dismissal off UI,
excludes duplicate taps before dispatch, and adopts only the returned committed native state.
A failed write retains the prior notice for retry; a disposed coroutine owner drops late completion.
Android's unlocked `MainScreen` hosts the dialog above identity routes, using the private
installation root. It shows only an undismissed core offer; reads and dismissal never initiate HTTP.
The same native snapshot supplies the Settings navigation badge. Later changes the interruption
only: the badge remains while core still offers that version, independently of the chosen identity.
The badge exposes the available version through localized accessibility text; Kotlin does not
compare versions or derive a separate update policy.
The native bridge exposes an explicit checker operation with distinct Busy/NotDue/Validated/Failed
results. Each result carries the documented committed or retained metadata; failure details are
plain diagnostics, never an actionable URL or proof of success. Android invokes it on
foreground launch/resume and Check now. Linux `updates.rs` exposes the same metadata through
`update_state`, `update_check`, `update_set_interval`, `update_dismiss` and `update_open_release`.
The About card uses core interval/availability/notice only; opening a release uses the fixed core
offer, never an external URL. A UI-smoke-only validated offer fixture verifies interval, available
notice and exact dismissal without network or package installation.

The pure `updates::coordinator::Coordinator` now owns simultaneous-trigger admission and attempt
completion for one installation. Its opaque ticket is consumed by completion; dropping it is
reaped once as failure. A checkpoint records an in-flight request so restore applies interrupted
request backoff, and clock rollback admits one catch-up without a retry loop. The shared checker
persists checkpoints before HTTP and after completion, and validates transport and feed/cache
trust before recording `Completion::Validated`. This enum is not a native caller's assertion of trust.
The shared native bridge exposes an explicit checker entry point; platform lifecycle wiring and
activation remain pending. The coordinator itself performs no IO or installation.

## Goal and boundary

Live-feed acceptance for v0.0.1 is complete. Update activation remains deferred and did not
block that release. Existing shared-core, native and presentation code remains
dormant, with check controls disabled and no lifecycle-triggered HTTP. Reassess the remaining
cost and obtain owner approval before resuming activation work; verify a real publication
before enabling checks. Do not publish an artificial release to satisfy this gate.

Once activated, notify a client when a newer release of that *client platform* is
available. The notice opens an official release destination; it never downloads,
installs or executes an update. A new `dyappd` tag alone is not a client update.
This page specifies the stable channel first. Prerelease opt-in needs a separate
contract and cannot silently enter the stable feed.

## Chosen source

GitHub Pages serves the stable JSON feed at
`https://abbat.github.io/dyapp/updates/v1/stable.json`. The verified v0.0.1 deployment
includes Android, Linux, Windows, macOS and iOS. Verify each future platform entry on the
live URL before enabling its client checks. The publication job runs after release
assets and their provenance attestations are available. It derives entries from published `vX.Y.Z` GitHub
Releases and records a platform only after its installable artifact, store
listing, or tested source-build path has been verified. Missing platforms keep
their last verified version; they never inherit the newest server or another
platform's version.
A publisher smoke test must check the feed over HTTPS after deployment.

The app accepts HTTPS from the exact `abbat.github.io` host and fixed project
path, with no cross-origin redirects, and limits response size (64 KiB). It
validates a versioned schema before use. A minimal shape is:

```json
{
  "schema": 1,
  "channel": "stable",
  "targets": {
    "linux-x86_64": {"version": "0.0.1", "tag": "v0.0.1", "method": "package"}
  }
}
```

`targets` uses `linux-x86_64`, `windows-x86_64`, `macos-universal`, `android`
and `ios` for the first release. `method` is `package`, `store`, or
`build-from-source`; unknown methods fail closed. The example entry does not
claim a Linux client release already exists. Feed data
contains no arbitrary URL, release-note HTML, script or executable command.

### Release candidate adapter checkpoint

`tools/scripts/release-candidates.py RELEASE.json TAG COMMIT` parses the bounded
GitHub REST get-by-tag response into Linux, Windows and Android package candidates
and macOS and iOS archive candidates.
It rejects draft/prerelease, unpublished or mismatched tags, duplicate or wrong-
version client assets, missing SHA-256 digests and invalid package sizes. The
commit argument must come from a separately resolved, checked-out tag; GitHub's
`target_commitish` can be a branch and is not tag proof. Candidate output has no
trusted `releases` or `targets` fields and cannot be passed to the feed generator
as verification evidence. `tools/scripts/verify-release-packages.py TAG` now
fetches the published response itself, resolves the tag against the checked-out
commit, downloads exact candidates, checks actual size and SHA-256, and requires
`gh attestation verify` to pin repository, release workflow, tag ref and commit.
Only then does it emit a trusted inventory for the feed generator. The tag
workflow stages `stable-update-feed` only after release publication and
verification. It packages the feed at `updates/v1/stable.json` for a dependent
Pages deployment job. The `github-pages` environment permits release tags matching
`v*.*.*` and the `main` branch used by the recovery workflow.
The workflow serializes tagged releases through Pages deployment so the next
tag reads the last deployed feed. It reads the
prior feed from the fixed HTTPS URL without redirects, with a 64 KiB limit.
A 404 is accepted only for the initial `v0.0.1` tag; later missing or malformed
prior feeds fail the release workflow. Server-only tags keep prior client targets.

### Client data boundary

`updates::feed::Feed::parse` admits at most 64 KiB and requires schema 1 and the
stable channel. Known target records have version, matching tag, a supported string method and an
optional `minimum_version` no greater than that release. Duplicate fields/target IDs, extra
known-target fields (including URLs and unknown compatibility requirements), malformed versions and
unsupported methods fail closed. Unknown future target IDs are ignored. A lower previously accepted
minimum is rejected as rollback and does not replace the trusted cache; a higher minimum rolls
forward and survives restart.

The typed result constructs the official information page from validated numeric
version components. Missing targets remain absent; parsing does not prove an
installed version is current. It authenticates neither hosting origin nor
publisher, and a store method still needs a separately verified pinned listing.
The fixed transport enforces origin and response bounds; actual source-bound HTTPS acceptance
is still required. The shared checker supplies persisted rollback/cadence state and the native
bridge exposes metadata/actions and the explicit checker operation. Android invokes it on
foreground launch/resume and on Check now; iOS activation remains pending. Offline parsing alone does
not enable any check.

### Shared HTTPS transport checkpoint

`updates::transport::Client` performs one blocking GET to the fixed endpoint, on an IO worker.
The pinned `ureq 3.5.1` adapter enables only rustls with WebPKI roots, preserving certificate/SNI
verification without Android platform-verifier JNI initialization. Redirect following and proxy
inheritance are disabled; no cookies or decompression feature is enabled. Its global network
budget is 30 seconds. Streaming reads consume at most 64 KiB plus one size-probe byte before the
existing feed parser runs. ETags must be bounded quoted ASCII metadata, with an optional `W/`.
A 304 requires an already schema-valid cache and never invents a first feed; other statuses fail.
The cache is restored only by common storage, not from platform-provided identity/ETag inputs.
This transport does not prove rollback, package compatibility or live publisher acceptance, and
does not update coordinator success until the shared integration performs those checks.

### Offline feed generator checkpoint

`tools/scripts/build-update-feed.py` turns a CI-verified inventory and optional
prior feed into schema 1 stable JSON on stdout. It checks structure, not
signatures or Pages. Release CI must verify published tags, asset digests,
attestations and source builds, fetch the prior feed from its fixed origin,
then deploy and smoke-test Pages. Client checks stay off until then.

The inventory has `schema: 1` and bounded `releases`. Each release has `tag`,
40-hex `commit`, `draft`, `prerelease`, `assets`, `attestations`, `source_builds`
and `targets`. An asset has `name`, `state: "uploaded"`, `sha256`; an attestation
repeats its name and digest. A source build has `target` and the release
`commit`. A target claim has `method` and, for `package`, an `asset`. Linux
requires `dyapp_<version>_amd64.deb`; Windows requires
`dyapp-<version>-x86_64-windows.zip`, uploaded with matching attestation.
`build-from-source` accepts only macOS and iOS with same-commit source-build
records. These records are CI assertions, not proof supplied by the JSON.
Android `package` claims require the signed APK and its verification evidence.
The generator rejects `store` claims and unsigned Apple archives claimed as packages.

Versions are compared numerically; server-only tags preserve platform entries.
Draft/prerelease client claims, duplicate tags, missing or failed assets,
absent attestations, invalid versions, same-version rewrites and rollback fail
generation. A malformed prior feed is rejected, never silently reset.

The client constructs the release page from the fixed repository and validated
tag: `https://github.com/abbat/dyapp/releases/tag/vX.Y.Z`. A store destination,
when applicable, is separately pinned in the app and enabled only after its
listing is verified. The UI must describe the notice as release availability,
not as proof that an installer is safe.

## Version and rollback rules

- Stable tags are exactly `vMAJOR.MINOR.PATCH` with decimal nonnegative
  components and no leading zeros except `0`. Parse components as bounded
  integers; never compare version strings lexically or as floating-point values.
  `tag` must equal `v` plus `version`. Unknown schema or channel fails closed;
  unknown target IDs are ignored so a later platform does not break older apps.
- Show a notice only when the target version is strictly greater than the
  installed app version and compatible with that app/platform. Missing target,
  equal or older version means no new notice. When the accepted `minimum_version`
  is higher than the installed Android version, the client instead replaces its
  unlocked content with a nondismissable update route to the same official page.
  The required state clears only when the installed version reaches that minimum.
  Protocol compatibility requirements must be explicit in feed schema before the
  publisher uses them; clients must reject an unknown requirement rather than guess.
- Remember the highest *validated* version observed for this target. A later
  lower feed entry is treated as rollback or stale publication and does not
  generate a notice. This is a local guard, not publisher authentication.
  Fix a mistaken release by publishing a higher version, never replacing a tag
  or reusing a version (the existing release ADR already requires this).
- A release gate checks that each advertised tag exists in `abbat/dyapp`, is
  published and stable, names the expected client artifact or verified store
  listing (or a tested source-build path), and advances only the targets
  actually shipped. A failed gate leaves the previous feed intact and fails
  the release. The publisher also verifies
  artifact provenance where available; the operator must still verify a
  downloaded package as described in the release manual.

## Trust and failure model

HTTPS authenticates the hosting origin and protects the feed in transit. The feed itself has no
C9 build attestation: it is derived from attested release packages, and clients do not treat a
feed claim as package provenance. The publisher runs in this repository's release pipeline with a protected Pages
deployment environment and narrowly scoped `pages:write` / `id-token:write`
permissions. This does not create a signing authority independent of the GitHub
account: a compromised repository or Pages deployment can lie about a version.
The fixed release URL, strict data-only schema, no automatic installation and
provenance instructions limit what such a lie can do. A malicious high version
can still suppress later notices on a device, and a malicious high minimum can force the update
route. Recovery needs an explicit operator-visible reset of the cached highest version and minimum
after investigating the publisher. No feed error may silently install anything.

Network errors, invalid JSON, unexpected redirects, missing platform entries,
rollback, and publisher failures produce no new-version notice. They must remain
visible to a manual check and in support diagnostics without exposing identity
keys or bootstrap/network configuration. The update request is independent
of the active identity and should carry no
Peer ID or user profile data.

## Check cadence and privacy

The app-level setting is shared by all identities on one installation. Offer
**6 hours**, **12 hours**, **24 hours (default)** and **7 days**, plus **Check
now**. A manual check does not change the selected interval. The default means
an attempted check no later than 24 hours after the last successful check
*while the app can run and network is available*, not a promise to wake a
suspended or closed app at an exact wall-clock time.

Persist `last_attempt`, `last_success`, the selected interval, the validated
feed and the highest seen version per target. A valid 200 response or a 304
with a previously validated cached feed counts as success; an invalid response
does not. On first launch or foreground resume, check immediately if no success
exists or the interval elapsed. While running, schedule the next attempt
between 23 and 24 hours after success for the default setting (proportionally
before the deadline for other intervals), with per-installation jitter to avoid
a common request spike. Coalesce simultaneous triggers into one request.
After a failure, retry with bounded exponential backoff from 15 minutes to 6
hours while the app is runnable; also try on network restoration, respecting a
15-minute minimum since the last attempt. A manual check can bypass that
minimum unless a request is already in flight. Do not spin on invalid metadata
or rate-limit responses. Persist wall-clock timestamps and clamp future times
after clock changes; use a monotonic clock for timers during one process run.
The shared `check_due` rule treats persisted future timestamps as invalid and
allows one immediate check after a clock rollback. Its caller must record that
attempt to avoid repeated checks. Timer jitter comes from a local stable seed:
the timer threshold is in the final 1/24 of the selected interval (23–24 hours
for the default); launch and resume use the full interval.

Use one HTTPS `GET` to the fixed feed path. Send no Peer ID, account token,
profile, bootstrap list, network name or per-installation identifier, including
in query parameters. The hosting provider still sees the device IP and normal
HTTP metadata. Do not add analytics to this check. An unavailable or malformed new policy does not
block app startup or change a stored identity; a cached authenticated obsolete policy still requires
the update route until the installed version catches up.

| Platform | While running | Background or closed | Catch-up |
|---|---|---|---|
| Linux, Windows, macOS | In-process timer while the app remains open or in a working tray/menu-bar state. | A closed process does not check; no new daemon or login item is installed. Sleep can delay a timer. | On launch, resume and wake. |
| Android | Foreground timer/lifecycle check. | WorkManager periodic work with network constraint is planned; Doze and battery policy can delay it. Its new direct dependency needs an ADR before implementation. | On foreground resume and connectivity restoration. |
| iOS | Foreground lifecycle check. | `BGAppRefreshTask` is best effort when permitted; `earliestBeginDate` is not a deadline. Disabled Background App Refresh, suspension or force quit can prevent a run. | On next foreground launch/resume. |

No mobile platform can guarantee a completed check in every 24-hour wall-clock
window while dormant. A hard deadline would need a separate push service and
still depends on OS delivery; it is outside v0.0.1. The UI must explain the
last successful check and that the next background check is approximate.
[Android WorkManager](https://developer.android.com/reference/androidx/work/PeriodicWorkRequest)
and [Apple BackgroundTasks](https://developer.apple.com/documentation/backgroundtasks/bgtaskrequest/earliestbegindate)
document these scheduling limits.

## Platform delivery

The notice destination is pinned by the installed platform and `method`, never
taken as an arbitrary URL from the feed. The publisher may advertise
`build-from-source` for macOS and iOS after verifying the published archive's bytes
and release-workflow attestation for the exact tag and commit. The offer opens the
official release page, whose notes link to the signing and installation manuals for that tag. An unsigned archive remains
ineligible for package delivery.

| Target | v0.0.1 publication | Notice destination |
|---|---|---|
| `linux-x86_64` | The published client `.deb` is listed in the live feed. | `package` opens the fixed GitHub Release page with verification instructions. |
| `windows-x86_64` | The published portable ZIP is listed in the live feed. | `package` opens the fixed GitHub Release page and warns that the ZIP is unsigned. |
| `macos-universal` | The live feed lists the verified ad hoc signed, unnotarized ZIP as `build-from-source`. | `build-from-source` opens the release page with the macOS signing and installation manual. |
| `android` | The signed `com.dyapp` APK is listed in the live feed. | `package` opens the fixed GitHub Release page. `store` requires a verified listing. |
| `ios` | The live feed lists the verified unsigned IPA as `build-from-source`. | `build-from-source` opens the release page with the iOS self-signing manual. `store` requires a verified listing. |

The Android publisher must also check a matching application ID, compatible
signing certificate and increasing `versionCode`. The SDK verification helper
`tools/scripts/android-release-package.py` reads `apkanalyzer apk summary` and
requires successful `apksigner verify` plus one signer matching a trusted public
SHA-256 certificate pin. It rejects incompatible/non-increasing upgrades and
permits an identical same-version replay. Inventory verification accepts the validated previous feed before comparing
Android packages; previous APK bytes require their own exact-tag provenance.
Candidate discovery and feed staging support the exact signed Android APK
alongside Linux/Windows. Android admission also requires the trusted public
certificate pin and the preceding verified Android APK for a newer publication;
missing or incompatible evidence blocks staging without replacing the prior feed.
Before GitHub release publication, a fresh Docker emulator installs the signed APK,
checks its installed package version and launches its main activity. This job
downloads the signed artifact from the signing job and receives no signing secrets.
Feed staging verifies the published Android APK and its upgrade compatibility.
Without these compatibility checks, installing the
candidate can fail or require uninstalling the existing app, which loses data.
[Android's update rules](https://developer.android.com/google/play/app-updates)
specify these conditions. The current Apple manuals describe the unsigned
builds; the Windows manual describes its portable ZIP. Platform-specific
publication and signing are existing release tasks; this design does not mark
them done.

## Why this source

| Option | Pros | Cons |
|---|---|---|
| Static Pages feed (chosen) | One cacheable request without a token; explicit per-platform availability; no GitHub REST quota shared by users behind one IP | Needs Pages setup and release publisher; stale feed if publishing fails; same GitHub account remains the trust root |
| GitHub Releases REST API | Existing release data, no separate publisher | Unauthenticated requests share a 60/hour/IP quota; latest-release ordering is not numeric version ordering; platform filtering and pagination complicate each client |
| App-store-only notices | Stores own listing and delivery on mobile | Does not cover Linux/Windows and cannot provide one version contract across clients |

The tagged [`release.yml`](../../.github/workflows/release.yml) collects tested
per-platform client artifacts with `dyappd` files. Verified Android packages additionally require
the signing, identity and upgrade evidence described above. It prepares a Pages
artifact only after release publication, exact package verification, and feed
validation. The Pages job depends on that step, has only `pages: write` and
`id-token: write`, and names the `github-pages` environment. A failed gate
prevents a new Pages deployment, leaving the last verified deployment in place.
Pages uses GitHub Actions. After deployment, verify the live HTTPS feed before enabling
client checks ([deployment guide](../operations/deployment.md)).
GitHub documents [Pages workflow permissions](https://docs.github.com/en/pages/getting-started-with-github-pages/using-custom-workflows-with-github-pages),
[release API ordering](https://docs.github.com/en/rest/releases/releases) and
[REST rate limits](https://docs.github.com/en/rest/using-the-rest-api/rate-limits-for-the-rest-api).

## Settings and notification UX

Settings exposes the four intervals above, **Check now**, installed version,
last successful check (local date/time or **Never**), and the current update
state. A failed check must not replace the last known valid version. Changing
the interval persists immediately and recomputes the next due check; shortening
it past due schedules a check, lengthening it does not force one. The setting
and dismissal state belong to the installation, not to an identity. While the
feed or platform destination is unfinished, controls remain disabled with a
specific explanation, as required by the [screen draft](v0.0.1-client-screens.md).
Android reads installation metadata off the UI thread through the shared
UniFFI object, independently of the active identity. Pending and failed reads
show explicit status and no fabricated interval selection or successful-check
date. Formatting a stored date uses the current locale and checked conversion
from Unix seconds; this metadata read admits no HTTP request. The Settings
status renders the core-derived current/package/source state and its exact
version, rather than always claiming not-published. Unsupported store targets
remain unavailable; an available state without its offer is a metadata error.

On a newly discovered higher version, show one in-app notice with installed and
available versions. While background execution succeeds, the app may also
request one OS notification for that version. Where permission is needed, ask
for it from a foreground Settings action before background notification use;
never prompt from a background task. If permission is unavailable or denied,
the in-app notice and Settings badge still work on next open. No permission is
required just to check. **Later** dismisses the interruption for that version,
not the Settings badge; a newer version can notify again. Do not repeatedly
show an OS notification for the same version. An installed version at least as
new as the notice clears it and the badge. No release notes or URL from feed
JSON are rendered as markup.

| State code | English UI | Russian UI | Action |
|---|---|---|---|
| `checking` | Checking for updates… | Проверка обновлений… | Coalesce repeated taps; keep Cancel/Back if the platform needs it. |
| `current` | Version {installed} is up to date. | Версия {installed} актуальна. | Show only after a verified feed check for this target. |
| `available-package` | Version {available} is available. Open the official release page. | Доступна версия {available}. Откройте официальную страницу релиза. | Open the fixed GitHub release page; explain package verification. |
| `available-store` | Version {available} is available in the app store. | Версия {available} доступна в магазине приложений. | Open the app-pinned store listing. |
| `available-source` | Source for version {available} is available. Build and sign it using the platform guide. | Доступны исходники версии {available}. Соберите и подпишите приложение по инструкции для вашей платформы. | Open the fixed tag and relevant manual; never present an unsigned IPA as installable. |
| `offline` | No connection. Last checked: {date/never}. | Нет соединения. Последняя проверка: {дата/никогда}. | Retry manually or wait for backoff/network restoration. |
| `untrusted` | Update information could not be verified. Try again later. | Не удалось проверить сведения об обновлениях. Попробуйте позже. | Keep prior validated state; do not open a feed-supplied link. |
| `not-published` | Updates for this platform are not published yet. | Обновления для этой платформы пока не опубликованы. | Never claim the installed version is latest. |
| `background-limited` | Background checks may run late; updates are checked when you open the app. | Фоновая проверка может задерживаться; при открытии приложение проверит обновления. | Show as an explanation when platform background work is unavailable. |

The notice controls are **Open official release / Открыть официальный релиз**
(or **Open store / Открыть магазин**, **Build instructions / Инструкция по
сборке**) and **Later / Позже**. Display release notes only on the fixed
external page, not as untrusted HTML in the app. In Android, Open leaves the notice available
until Later (including Back) durably acknowledges it; a successful browser handoff disables another
Open tap in that mounted dialog. A failed handoff stays visible and retryable. A pending write
disables both actions, and write failure keeps the notice. Replacing or disposing the displayed
offer retires its callbacks, so old UI events cannot open or dismiss a replacement notice.
Android's existing mail worker checks for a cached OS notice after its profile/node receive and
search operations have returned. This installation-scoped step makes no HTTP request. Foreground,
app permission, update-channel permission and worker-stop gates run before the atomic core claim
and again before posting. Its separate `updates` channel and notification ID cannot replace mail.
The immutable browser tap uses only the core-provided release page; the secure-lock-screen public
version shows just the app name. A blocked or failed post leaves the in-app notice and Settings badge,
and cannot change the mail worker's completion result. For a core-supported available offer, Android
Settings shows actual app/channel permission and an explicit permission or system-settings action.
This action never changes chat-notice preferences, checks the feed or dismisses the in-app offer.
Its pending and retired openings reject duplicate launches and stale results. Returning to a resumed
Settings screen rereads permission without releasing a still-pending system launch. Live feed activation remains separate.
The dedicated Android `suite=updates` native visual matrix covers five notice outcomes and five
permission outcomes in the production About frame, with source-bound metadata. Pending and failed
permission launches use a controlled ActivityResult registry; query failure and allowed/blocked
states use the platform-read boundary. Actual capture and frame review remain required for acceptance.
Background failures do not
raise repetitive dialogs or OS alerts; manual checks explain the failure.
The common snapshot stores per-target dismissal and OS-notification version
marks. Actions name the exact displayed version, so stale completion cannot
consume a newer offer. A native OS request is permitted only after an atomic
first claim is committed; a crash after that commit may lose an OS alert, but
leaves the in-app notice and Settings badge available. Native permission must
be available before claiming. Missing notice fields in earlier valid snapshots
default to no marks; malformed or regressing marks fail closed. The shared `notices::dismiss` and `notices::claim_notification` actions reread
current state inside the short SQLite transaction and return acknowledgement
only after commit, including while a separate HTTP lease is held. Native UI
and OS integration remain separate from these shared persistence rules.
For background callers, `notices::claim_pending_notification` selects the eligible current offer
and commits its OS mark in one transaction before returning an optional canonical plan. The common
native bridge exposes that plan directly, so Kotlin neither picks a version nor acknowledges an
uncommitted candidate. Native permission must be available before this action too.

## Acceptance matrix

- A valid higher version for the installed target yields one localized notice
  and a persistent Settings badge; equal/older/missing target yields no false
  notice. A later higher version notifies again after dismissal.
- Manual check shows `checking` then `current`, available, offline, untrusted or
  not-published as appropriate; background checks update state without an error
  modal. Denied notification permission leaves the in-app notice intact.
- Changing the interval persists across restart and identities; fake clock,
  sleep/wake, offline, retry, 304 cache, and simultaneous foreground/background
  triggers follow the cadence rules. Android and iOS tests assert catch-up on
  next launch, not a fixed 24-hour wake-up.
- Every notice opens only a platform-pinned destination. Apple source-build
  states never claim an unsigned download can be installed. EN/RU copy and
  accessibility labels describe the same state and action.

## Checks before implementation is complete

- Publisher fixtures: server-only release, one platform only, out-of-order tags,
  draft/prerelease, missing asset, failed attestation, and rollback. Only a
  verified published client target may advance.
- Client fixtures: bad schema/host/redirect, malformed or very large version,
  older/equal/newer versions, target absent, and stale feed. Assert that no
  response-supplied URL is ever opened and no key or profile data is sent.
- Enable checks only after the Pages URL and platform destinations have live
  end-to-end smoke checks. Keep this design and the platform manuals aligned
  with the implemented behavior.
