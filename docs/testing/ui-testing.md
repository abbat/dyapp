# UI Testing: Practical Guide

Android, desktop and Apple catalogue values come from the
[shared translation sources](../development/translations.md).
Regeneration checks compare committed output bytes; native UI builds use the committed files and
need no generator. Existing dynamic-key, unused-key and source-reference checks still run on the
native output. The repository translation test compares actual desktop/Apple values and Android
key inventories; SDK resource compilation and rendered native checks establish separate evidence.

Localized native hosts wrap their context to supply actual configuration to child windows.
Theme and appearance code resolve the Activity through AndroidX `LocalActivity`, never by
casting a View context. `LocalizedDialogScaleTests` exercises the real wrapped host and
checks both Activity ownership and the native View font scale before accepting themed content.
The general Android instrumentation runner excludes the two fixture classes requiring the
system app-lock PIN. The manual Android visual workflow runs those classes explicitly in
`system-app-lock`. It reuses the exact Android
build producer's APKs and one disposable API 31 emulator with no host node. A Compose override
mounts those verified APKs read-only in the emulator for this suite. It runs the native Settings
enrollment and SystemUI checks, retaining the APK digests and instrumentation receipts.
Settings exposes uppercase footer labels through accessibility. The fixture accepts the
case transformation while requiring a visible clickable button in Settings. On failure,
the host captures the Settings screen before clearing the disposable credential.
Choose a producer that contains the app-lock scenario. Ordinary visual suites keep both widths.

The app-lock restoration fixture creates one controlled IO gate per startup owner, waits for
actual read entry before releasing it, then asserts the exact initialization history and retained
private saveable state. Every owner/read/completion transition receives a fresh failure deadline.
The opt-in Android `SystemAppLockTests` scenario exercises the real SystemUI prompt on a
disposable API 31 emulator with an enrolled test fingerprint and device PIN. It waits for the
prompt's accessibility state before each input, checks rejection and cancellation, and then
requires both enrolled fingerprint and correct credential to reopen the same local ID. The
instrumentation needs a host coordinator for fingerprint events. Enrollment advances the AOSP
Settings reading gate with More or the consent scroll action and waits for the real I agree
button before starting sensor input. The host checks the instrumentation result before counting
expected sensor phases. Ordinary suites leave enrollment skipped.
The API 37 permissions lane also runs the native Compose accessibility journey and its negative
fixture. The journey enables the AndroidX accessibility checks and observes the main Profile, Chats,
Search, Network and every Settings category plus the identity collection. Each checkpoint requires
its destination semantics and records the visited state; the final receipt is complete only for the
full inventory. The fixed App lock control is awaited directly rather than reached with an invalid
scroll action. The fixture proves a 20 dp touch target raises the native accessibility exception.
These two classes are excluded from the API 31 suite rather than reported as skipped there.
The iOS `AppLockReadinessTests` hold real native storage reads behind explicit entry/release
signals. They verify protected loading, read failure and Retry on the same handle, confirmed
absence/off, and disposal before completion. XCTest callbacks end each wait immediately;
independent failure deadlines bound a broken transition without adding successful-test delays.
The native settings-anchor scenario lives with `LaunchTests`, whose instance helpers own isolated
launch and explicit creation with stable control geometry. Pure geometry replay stays in
`RevealGeometryTests`.
The iOS reveal helper reads its form, navigation bar and keyboard from one native accessibility
snapshot so navigation cannot retire a queried collection between existence and frame reads.
Known partially exposed rows request their measured edge clearance rather than recentering across
the viewport; geometry replay tests cover both directions with actual CI scroll-response gains.
Each reveal has one absolute deadline for all gestures and readiness. If no drag is available or
the state repeats, the helper waits for target existence or a geometry change for the remaining
time instead of failing before deferred SwiftUI layout can finish. Only an immobile final state
exhausts that deadline and fails.
Fixed chat controls outside the scroll view wait for native readiness directly. The thread viewport
is used only to reveal rows inside the thread. Contact new-device evidence checks the fixed notice
and acknowledgement against the visible chat container after the acknowledgement becomes ready.
The safety-copy and denied-camera journey starts with the published-owner fixture and receives a
real like from a distinct peer. Publication UI has its own journeys.
`CountBadgeTests` measures 1/9 as equal-width/height circles and 10/100 as expanding capsules at
normal and accessibility Dynamic Type sizes. `SettingsCategoryTests` fixes all six top-level SF Symbol
mappings; native Settings/Chats jobs retain the accessibility, update and appearance acceptance.
The iOS `ChatComposerTests` deliver typed Accepted/Queued/failure completions directly to the
presentation owner. The model is `composer`; the distinct `composerInput` view binds its draft.
They exercise text revisions (including change-and-back), successor edits,
held drafts, retired openings and missing/deleted/rotated targets without a clock or scheduler.
`ChatOwnerTests` exercise real feed activation/deactivation, same-peer different-slot ownership,
switch-away-and-back, and refusal of an obsolete request before any native action executes.
The iOS `IdentitySessionTests` control read and mutation completion order. They check that initial
loading never offers Create, stale reads cannot replace a commit, an admitted mutation survives its
initiator's cancellation, another mutation is refused, and failure reads back authoritative state.
Persistence warnings remain until acknowledgement. These tests use explicit entry callbacks and
fresh failure deadlines, without sleeping or running a simulator locally. Network cancellation
uses the common single-use attempt before dispatch; the native network tests preserve exact
saved draft and prior active settings through cancellation and an independently fresh retry.
They do not repeatedly sleep and resend Cancel or assert a guessed elapsed duration.
`NetworkAttemptTests` additionally holds the actual exported-registry credential callback only after
constructing its bound worker, cancels during admission, then releases it and waits for actual
completion. It requires no draft write before cancellation, an independent retry and refusal after
removal without directory resurrection. `NativeTestSignal` shares the one-shot completion/deadline
helper with app-lock readiness tests; these native fixtures use no local emulator. `BoundProofTests`
also requires removal to complete with an idle proof handle, then refuses a later step without
recreating storage. `PeerPhotosReadinessTests` holds native preparation behind an entry/release
signal, prepares a successor with the same Peer ID in another slot, and rejects the old completion
without refreshing the successor cache. The native constructor is checked off the main thread;
successful cache reuse avoids another factory call. `SearchOwnershipTests` deliver sample callbacks
directly: same-peer slot changes, cancellation/retry, switch-away-and-back and unchanged-selection
reopening. Cancellation returns to idle, and an obsolete callback cannot alter the retry before or
after it produces results. These cases check presentation ownership. `BoundSearchTests` separately exercises the real
exported registry/Keychain: pending slots refuse search and names before database creation, idle
workers allow removal, and later calls cannot resurrect the deleted directory.
`FavoriteActionTests` directly controls read/write completions: duplicate admission, obsolete reads,
independent presentation tickets, unknown-state Retry and typed blocked-save failure. These prove
presentation behavior only; actual private persistence, no-Like staging, own-device sync and rendered
iOS journeys remain separate native acceptance. `SavedProfilesTests` checks duplicate list admission,
close/reopen tickets, stale row actions, failed-read versus empty-list distinction, retained rows after
failed removal and a same-Peer-ID identity replacement under another slot. The production list reads
only `favorite_peers`; public profile/media requests belong to an explicit Open action.
`NativeFavoritesTests` uses actual registry-owned sessions and per-slot Keychain wrapping to save,
reopen, remove and isolate favorites while retaining empty local chat/Like state; typed invalid/self
refusals cannot create rows. The two-peer liked-profile UI journey saves without Like, opens the
private list in Search, checks the exact peer, removes/re-adds from the page and removes from the list
before continuing its existing pass/unpass/match journey. Every transition waits for actual control
or state readiness. The DEBUG peer creates a fresh identity on each process start, so this UI journey
does not relaunch it as if it were a stable counterpart; persistence is checked separately by native
session reopening. Actual own-device sync and rendered EN/RU/enlarged acceptance remain separate.
`LocalCollectionUITests.testSavedCollectionSearchesTheCompletePeerID` saves a real result, searches
the local collection by its complete Peer ID, checks the empty state and Refresh, then opens the
unchanged target. The `dyapp-ffi` pager regression covers 32/33-row boundaries, full-target/local-name
matching, query reset and stale-cursor clamping through the actual exported DTOs.
`ContactNoteStateTests` controls private-note completions without clocks: unknown/read-failed stays
noneditable, failed save/clear retains the text, submission freezes its exact value, and late reads
or another opening's results cannot overwrite the current draft. This presentation model delegates
all text/target policy to native errors; its UI/native adoption is verified separately.
`NativeContactNoteTests` crosses real registry/Keychain sessions for exact UTF-8 preservation,
reopening, identity isolation, clear and blocked-contact access without local chat/Like effects.
Its native boundary case accepts 2000 supplementary Unicode scalars and refuses a 2001st scalar,
hidden text, tabs and non-NFC input while preserving previous bytes. The existing two-peer UI journey
also saves multiline private text, reopens the same profile, checks the editor value and clears it,
waiting for each actual status. These authored tests require `native - ios`; they do not establish
own-device synchronization or rendered-language acceptance before execution.
`MailNoticeAdapterTests` consumes typed common mail notices without recounting rows or selecting
history. It checks quiet no-notice/unauthorized states, fixed-mode resolver exclusion, literal text
and sticker presentation, blank-body fallback and the exported core sender-label bound. Existing
app tests retain all three OS preview choices and the single replacement request ID. Shared core
mail-notice/native-pass tests separately cover mute/block, request/Like totals, owner mismatch and
newest-media selection; no duplicate Swift policy helper remains.
The iOS registry suite drives collisions at the actual native `contains` callback: stranded
credentials or a newly occupied directory must be skipped without overwriting their payload.
Picker/invalid-pointer fixtures seed those states after atomic core creation, which already selects
its new identity. Erase failures use locked callback control; preserved wrapped bytes and survivor
Peer IDs remain checked independently of native error wording. `IdentityOperationTests` probes the
actual registry lock with a nonblocking exclusive attempt inside the Swift operation closure, then
requires admission immediately after return. Wrong Peer IDs and incomplete slots refuse before the
action and preserve original bytes; no competing mutation is started behind a held lease.
DTO tests retain a known recovery
Peer ID and committed persistence warnings without converting them into retryable failures.
Slot-selection assertions compare the returned `IdentityUpdate.resolution` with the full ready
candidate and Peer ID; the update itself is not a Peer-ID string.
The iOS real-peer sharing scenario opens an incoming ordinary link naming the app owner, shares
that own profile into the distinct established conversation through the common native operation,
and waits for the peer's acknowledgement of exactly one matching owner-authored link. Its fixture
uses native IO completions and persisted readiness predicates with a fresh failure deadline per
protocol stage; Accepted/Queued are committed and never retried as new text.
The iOS forwarding fixture waits for the destination to store the forwarded photo before sending
its final acknowledgement. If that reply enters the durable outbox, the fixture drives native
receive passes until the same message ID reaches node acceptance or device receipt. The UI
journey still waits for the destination acknowledgement to appear in the sender's chat list.
The localized iOS chat-actions journey waits for the mute menu item to have a stable, hittable
frame, then waits separately for the chat header Back button to become hittable. The list row
must show the saved contact name and muted state before the test captures evidence.
Fresh-identity chat and receive fixtures use an owned `NativeSlotFixture` storage context;
`skipNetworkEntry` alone reuses existing device identities and cannot establish empty storage.
The chat empty-state test checks its native registry and chat rows, retains the no-badge assertion,
and verifies the displayed peer against that same owned identity. Fixture context wrappers retain
the caller's Activity chain while overriding only application storage.

Real-IME owner checks refetch control semantics on every readiness attempt and combine those
measurements with the current native window transform and visible frame. A failed containment
check reports the control tag and measured rectangles. A glyph failure additionally records its
index, current rectangle and visible frame, active accessibility root, matching editor selection,
focus/visibility, extra-data refresh result, current full text-layout size and selection after that
refresh. Clipped accessibility rectangles must retain the glyph's full measured dimensions at
physical-pixel precision; mere nonempty containment is insufficient. Stale pre-keyboard
geometry cannot establish readiness or obscure a persistent enlarged-text layout defect.
The owner code editor keeps its bounded multiline layout and internal scrolling, retaining the
complete code. Capture the AlertDialog body's `maxHeight` in its `BoxWithConstraints` scope before
entering `ColumnScope`, then pass that value to the editor. The editor follows the current body
height down to Material's outlined-field minimum. Its visible label is measured separately and
also names the editor for accessibility. Below the minimum, the outer body scrolls while the field
retains room for its padding. The real-IME
matrix still requires start/middle/end glyphs and both actions inside the live viewport.

Scrollable contrast rechecks center a text block when it fits the current nested content space,
including measured container padding. Oversized text keeps start alignment. This avoids testing
ordinary text against rounded scroll edges while retaining same-node axe pass/fail requirements,
real foreground-overlap negative controls and scroll/focus restoration. Scrollable calibration uses
the actual modal class for both ordinary and oversized text. The modal calibration checks the
background's hidden state during the axe call and its restoration afterward. It also checks that
axe still reports unreadable modal text and foreground overlap.

Focused `link-review:`, `publication:` and `received-views:` captures use ordinary initialized
scenario dispatch. Only `link-send:`, `link-wait:`, `link-disconnect` and `link-wiped` enter the
separate inter-client link protocol; a broad `link-` prefix would misroute profile-review captures.
The wipe journey also covers early outbox-retry refusal: it uses the same `Session::revoked_or`
classification as mailbox pages, allowing `wipe_if_revoked` to observe `REVOKED` before page reads.
The native `DYAPP_REVOKE slot=... dispatched=...` receipt records the selected slot and whether
`page.eval` accepted the revocation event; a receipt without `dispatched` records a missing page or slot.
`DYAPP_REMOVE` records entry and the outcome of `remove_identity`. The linked-device smoke wraps the
real JS revocation handler to report its slot check, completion and dialog state when no wipe appears.
The Node dispatch fixture executes the real entry callback for every capture theme/text scale and
rejects similar unknown names.

Desktop `link-review:<theme>:<scale>` smoke captures choices, photo failure, preview and saved
states in EN/RU, light/dark and normal/200% text. The native runner requires every declared Linux
440/1280 frame and records source/executable/image hashes under `link-review-shots-*/receipt.json`;
Windows/macOS execute the UI audits and retain receipts without claiming Linux-only pixel capture.
Desktop CI retains these directories. Controlled IPC makes these presentation checks reproducible;
actual core/native recovery authorization tests remain separate acceptance.

Desktop `publication:<theme>:<scale>` uses the same locale/theme/text matrix and receipt contract
under `publication-shots-*`. Its 16 Linux frames show the real editor after a controlled accepted
publication with remaining local changes; the check asserts the pending status and preservation of
raw editor input. Native publication/core outcome tests separately prove persistence and authority.

The manual `android-node-fixture` workflow accepts an exact successful main Android producer run.
It reuses that producer's validated host `dyappd`, generates a deliberately public test credential
with 22-bit node proof, verifies it using production `probe-key`, and uploads it only after matching
the generated Peer ID. The artifact retains producer metadata, generator source/run and binary/key
SHA-256 receipts. Invoke it with `gh workflow run android-node-fixture.yml -f producer_run=RUN`.
This provisioning workflow builds no APK and starts no emulator. Never use its public credential
for real nodes or user data. Before provisioning again, inspect successful trusted Android runtime
artifacts: they may already retain an isolated test-node credential with sufficient proof.
The worker emulator lane installs `tests/fixtures/android-worker-node/node.key` into fresh `0700`
storage using its pinned SHA-256 and exclusive `0600` destination. This deliberately public fixture's
`provenance.json` records its generator, producer, binary hash and required 22-bit proof.
The raw protobuf key is marked binary in Git; it is not UTF-8 text.
Production `dyappd keygen` recovers the installed key, validates that proof and writes its node ID;
`probe-key` revalidates the key and binding, and startup requires the pinned public ID. Missing,
altered or invalid data fails startup without fallback random proof search. Other emulator lanes
retain their existing lightweight generation policy; worker runtime traffic still uses 8-bit proof.
The `android_node_fixture.install` helper accepts only bounded regular-file bytes matching
the pinned SHA-256. Its refusal tests cover altered/missing/empty/oversized input and source/destination
symlinks. The equivalent CLI is
`python3 -B tests/scripts/android_node_fixture.py --source FILE --destination FILE --sha256 DIGEST`;
a nonzero exit stops startup. Existing destinations are never replaced. Installer unit tests alone
do not establish native cryptographic proof or actual emulator acceptance.

`ChatLinkHostsTests` renders actual message bubbles through the shared JNI URL projection. EN/RU
captions retain ASCII/Punycode, the additional Unicode spelling, nondefault ports and deduplication, exclude misleading
credentials, update after edits, and disappear for deleted/null/no-web-link text. Normal and 200%
font cases check actual text layout; completion uses Compose synchronization, without sleeps,
network requests or a Kotlin parser fixture. Full native visual review remains separate acceptance.
`ChatLinksVisualTests` supplies the dedicated `linksVisual=1` capture fixture for production chat
layout in live/edited/deleted states, with actual native text-scale and geometry witnesses. It is
excluded from ordinary instrumentation. The independent `suite=links` runs it with `linksVisual=1`
and requires 48 EN/RU/theme/font/top-bottom frames per width under
`files/chat-links-visual/<width>/`. `android_visual_archive.py --kind links` verifies exact source,
complete live/edited/deleted inventory, real native scale and PNG geometry. The same verified remote
archive collector retains this phase. Authored fixtures and validator regressions do not prove
captured or visually reviewed acceptance.

`ReadmeVisualTests` supplies the Android README fixture. Explicit instrumentation arguments
`readmeVisual=1`, `sourceSha` and `expectedWidth` enable it. It renders a matched profile and
a short conversation with fictional data in the production Compose layouts. It waits for the
profile match and name or both chat messages before saving each frame. Its
`files/readme-visual/<width>/manifest.json` binds the four light-theme, normal-font frames to
their source commit. See [Regenerate the README illustrations](#regenerate-the-readme-illustrations).

`NativeClientUpdatesTests` checks the actual JNI metadata bridge: the native installed version
matches `BuildConfig.VERSION_NAME`, fresh state never claims current, and all four installation
intervals survive a separate native handle. This fixture performs no HTTP and does not enable
update controls; live-feed, lifecycle and notice acceptance remain separate.
`UpdateMetadataCardTests` gates read completion explicitly, rejects a fabricated selected
interval during loading/failure, and checks that an out-of-range Unix timestamp cannot wrap
into a misleading date. `UpdatesCardTests` waits for the actual persisted selection before
asserting the disabled pre-publication controls. Owner replacement/disposal is covered by
the shared `NativeReadTests` used by this card. `UpdateAvailabilityTests` renders
typed core current/package/source states and absent/unsupported/malformed cases,
asserting localized copy without any version comparison or network request.

Private profile-view checks separate presentation lifetime from core policy. Android
`ProfileViewDisclosureTests` waits on controlled IO entry/completion signals and checks readiness,
disposal, replacement and exactly one invocation per opening. Native Rust checks cover actual
owner/context/default-off/block admission; they do not become accepted merely because Compose
fixtures pass. A channel-gated native regression holds the real shared contact mutex while both
opening factories must complete before its release, then rejects both original tokens after
context invalidation. Core observer controls retain unique-generation/ABA and fail-closed poison
checks; no elapsed delay establishes capture readiness. `node tools/web-lint/profile-view-fixtures.mjs` exercises the exact dependency-free
browser controller with held Promise completions and per-case failure deadlines. The native
desktop smoke drives the actual profile page and verifies close/area retirement. Its two-peer
journey opens a profile before either client likes the other, then checks encrypted delivery and
the rendered received list with the recipient's sending off. The view must leave likes, matches
and chat rows untouched.
The Android received-list hint uses `profile_views_received_hint`; the privacy policy uses
`profile_views_hint`. Keep these resource names distinct across all `values*` XML files. The repository checker rejects
duplicate main string declarations, including aliases, within each qualifier across feature XML files;
translations and other qualifiers remain independent.
The iOS launch UI suite checks that a malformed owner-side link invitation displays a validation
error before the confirmation action appears and preserves the selected Peer ID. It also checks
receiver cancellation and invitation replacement with a live local seed. The native
`DeviceLinkTests` check cancellation without installation, QR generation and rejection of an altered
invitation. They then exercise the Swift approval, loopback mailbox, install receipt and
Keychain-backed identity reopening across two independent registries. The published-owner fixture
also checks both live device lists, confirmed revocation, and removal of the linked slot and its
Keychain wrapping key while both original slots remain readable. After link resume, it saves and
then removes a favorite on the owner and requires both changes to arrive on the linked registry
through ordinary mailbox receives, without sleeps. A separate native test checks
that the revocation probe without an active network preserves the identity slot and its wrapping key.
`DeviceLinkUITests` drives the production receiver, comparison, linked-device list and Disconnect
confirmation. Save is revealed from the noninteractive preview heading so the just-tapped Preview
button cannot intercept the scroll drag. Disconnect authenticates through the production gate with
the deterministic `--device-passcode` fixture. Its fixture-only auto-approval uses a second real registry, a published
owner and the same local node. The fresh-slot test completes setup directly. The EN and RU comparison tests
save a private draft with a different name in the newly installed slot, then select the published
name, preview, save and resume through the production UI. They wait for preview and private-save
completion and check that Resume stays unavailable until the private save completes.
The same EN/RU cases export the comparison, preview and saved states alongside the linked
and revoked device states. Each PNG has a geometry receipt with the actual Accessibility
Medium category of its visible control.
`ChatDraftBoundsTests` checks the exact multibyte message limit, rejection of oversized input and
restoration of the last valid draft through the production Compose state saver. The native forwarding
journey also rejects an oversized edit and checks the retained draft after recreating
`MainActivity`. The app stores the chat route and draft under the stable identity key so the
new sticker-manager and forwarding sessions can reopen the same conversation. A failed restored-chat wait
reports the Compose semantics tree.
The Docker APK build retains Gradle stack traces on failure so dependency-resolution errors
can be investigated from its captured build log. The build records its Maven Central
endpoint choice so the separate offline unit container uses the same Gradle cache entries.
`ReceivedViewsCollectionTests` renders the production Android collection and native pager with
controlled read completions: loading, exact-target search, failed-refresh retention, explicit retry
and retired-owner actions. Loading copy names the received-view list; the profile-loading resource
belongs to profile fetches. Captured row callbacks must also refuse after query replacement removes
the row, while the current target still opens. The shared collection-row geometry matrix includes its full identifier
and UTC date/Open action in EN/RU, light/dark themes, at normal and enlarged text. Collection rows
reuse `IdentifierText` with the receiving/device UI: fixed display groups, exact raw accessibility
text and the actual grouped text-layout callback. Geometry checks reject line breaks inside groups;
visible Peer ID/local-entry labels and spacing distinguish identifiers from status/action prose. The identifier
layout must expose the actual requested native font scale, and the full date must fit below it. These are runtime checks, not evidence of
fresh rendered acceptance until the corresponding source-bound Android CI has executed them.
`node tools/web-lint/received-view-fixtures.mjs` checks the dependency-free received-list request
controller with explicitly released promises: core page/cursor pass-through, pending-action refusal,
refresh failure retention, query replacement and retired completions. The CI web entrypoint invokes both Node fixture suites through the mapped quiet runner with the
explicit spec reporter; real assertion-failure controls verify test names, source and errors survive.
The controller owns UI request lifetime only; the shared Rust pager retains filtering, counts and cursor policy.
`node --test tools/web-lint/search-recovery-fixtures.mjs` checks search recovery request lifetime:
explicit-only confirmation, immutable review tokens, retained confirmed receipts, typed refusal refresh
and retirement during preparation, confirmation or rendering. The mapped `web-search-recovery-fixtures`
CI check retains assertion diagnostics; signing and delivery authorization remain in Rust.
The native smoke bridge regression checks every direct `appBindings`/`appApi` reference against
its declared getter/setter namespace before building a webview; runtime checks still prove behavior.
The Tauri received-view smoke drives the actual Privacy pane: read-only loading, unchanged native
cursors/dates, query reset, failure retention, explicit profile opening and Back focus after read
completion. A held refresh completes after leaving the pane and must not replace known rows or
admit a captured old row. These native webview checks run in desktop CI. Hidden-ancestor controls
hide only the identity shell, without an area/identity event: a late disclosure preparation cannot
submit, and a connected old received-row button cannot fetch a profile. Guards observe actual
rendered rectangles rather than child-only hidden flags; each control restores the original shell
in `finally`.

Core message tests cover bidirectional overrides, invisible characters, private-use code points,
decomposed accents, combining-mark runs, a 64 KiB word, and preserved emoji and script shaping.
The list and notification regressions verify that legacy text is cleaned for presentation.
Android's external loopback peer sends the Unicode and full-size word fixtures before the
incoming PNG checks. The guest verifies the resulting native text by message ID. A separate
Compose case measures the rendered chat bubbles and checks that a neighboring row stays clear.

Android's native client diagnostics test opens two fresh identities and reopens the first. It
checks that traffic is unavailable without an exchange and compares each store measurement with
its SQLite database, WAL and shared-memory file sizes. A separate Compose case publishes through
the loopback node, compares both positive traffic values against the native session after Refresh,
and verifies unavailability after switching to an unused identity. The EN/RU cases render the
production diagnostics with enlarged text and wait for Refresh to become enabled again.
iOS exercises the localized Refresh button at Accessibility Medium and checks for a positive
message-store byte measurement. The English journey also displays both positive traffic values
after publication. Native binding tests compare exact SQLite file sizes and verify that traffic
produced by loopback search is unchanged on returning from an unused identity.

The desktop peer-photo regression checks that cache admission produces fresh JPEGs and refuses
malformed and oversized sources.

The desktop smoke suite cancels a held search through the Search form, starts a replacement,
and verifies that the cancelled response cannot change its loading state or displayed result.
It also checks continuation after an empty partial page, reuse of the original request, and hiding
of the continuation action at exhaustion. The public-profile Search case measures all offered
filters at 720 and 360 px: short fields must precede the long Russian interest hint, the mutual
row needs a positive section gap, and the form must not overflow horizontally. The result-card
check also rejects identifier chunks in the name and verification text while requiring the short
Peer ID fallback to keep its dedicated identifier element. The favorite profile-view case measures
at least 8 px before the favorite card and 4 px before its hint at 720 and 360 px. The public-name
view also checks facts-first order, one gender entry, a name-only title and one last short Peer ID
whose Copy action returns the full ID. The safety case requires localized contact-mark wording,
a trusted-channel explanation and self-reported claims before checking confirmation and Cancel.
The Settings identity inventory also requires continuous name and storage-mode text without
identifier chunks.
The iOS search cancellation journey holds the first search completion in a Debug fixture, taps
Cancel, and checks that a replacement search can render a result. It releases the held completion
through the same session completion handler and checks that the replacement remains visible.
The iOS chat-list journey uses Accessibility Medium text and a real peer reply, checks the
preview row fits the window width and can be tapped, and opens the full conversation. ChatView
coalesces reads through the current feed version, so mailbox updates cannot cancel away a completed
send or receive before its history renders.

The five Android update-dialog prototype outcomes run `update-fixture-tests.js` after capture.
The `update-required` capture is a static non-dismissable dialog with only the official release action.
Five `update-notice-permission-*` Settings outcomes run `update-permission-fixture-tests.js`,
covering explicit readback completion, refusal, read retry, pending duplicates and retired callbacks.
These presentation samples never request platform permission or activate feed checking.
Desktop `smoke.checkUpdates` uses a UI-smoke-only committed offer to verify the weekly interval,
available notice and exact dismissal without network or package installation. The release action
is present, Settings availability survives dismissal, and the inline notice hides.
The four Android and Desktop `reaction-*` prototype states cover aggregates, the picker, reactor
disclosure and pending presentation with localized labels and 48 px targets. Desktop
`reaction_view_tests.rs` proves the history DTO, newest preview and unread count; `reactions.js`
covers exact add/remove, reactor disclosure, stale-peer refusal and localized delivery failure.
The Desktop loopback peer flow adds `reaction-add`, `reaction-seen`, `reaction-restart-remove`,
`reaction-removed`, `reaction-before-clear` and `reaction-cleared`: real add/remove and preview
updates, persistence across fresh client processes, and removal of an active reaction by Clear chat.
Desktop group history has Rust aggregate and durable group-read regressions; the latter preserves
mention unread state. `groups.js` checks the exact visible group target, stale-response refusal and
hidden-to-visible read completion, while `reactions.js` proves that a group target uses the shared
exact submission and refreshes its own group history once. Android
`GroupScreenTests` verifies the same long-press path and exact group/author/message key. Its
blocked Team→Other regression also proves that only the current successful snapshot marks read,
while the FFI two-group regression checks exact scoping, restart persistence and repeat idempotence.
iOS `NativeGroupFeedTests` drives the real UniFFI read transition and its two-group completion helper
proves that only current successful snapshots mark the exact group; stale and failed results do not.
Shared-core
`reactions_converge_across_devices_and_offline_restart` supplies the actual metadata-group transport
coverage: two owner devices and the other member add/remove different reactions with restart and
read markers, so a separate Desktop-only group protocol harness would be redundant.
Shared chat-preview and mail-notice tests prove the reaction body. Android `MessageReactionsTests`
covers long-press and aggregate-button opening, exact add/remove, reactor disclosure, 48 dp targets,
large text and localized failure. Message/sticker menu regressions retain existing actions in the
same sheet, and deleted texts expose no reaction picker. `TwoPeerReactionTests` drives the real
UI-to-FFI add/remove path on the loopback node, checks the exact reactor/count and verifies that
closing and reopening the peer with its saved wrapped state preserves additions and removal tombstones.
The seven Android `search-recovery-*` prototype states run `search-recovery-fixture-tests.js`:
explicit completion releases pending actions, stale reviews require a fresh read, delivery retry
cannot confirm again, and retired callbacks cannot revive a card or change editor fields.
These samples prove presentation behavior only; core/native owner authority remains separate.
Controlled completion signals check pending admission, failed acknowledgements, browser failure/retry,
exact external destination, persistent availability badge and retired callbacks; live native/core
acceptance remains separate. Actions use the existing current-geometry reachability helper.
The five Android `settings-views` prototype outcomes run `views-fixture-tests.js` after capture.
Loading copy describes the local list read. An empty collection has one dedicated status; a
search miss in a populated collection retains distinct no-match feedback. Their checks cover these
states and the actual CSS-token gap between search/status and date/Open, alongside read-outcome
rows/errors, full-target search across bounded pages, explicit Open and
current-geometry control reachability. Non-shipping samples reuse existing prototype collection
navigation; production Android and Tauri filtering/paging remain owned by the Rust core.
`ReceivedViewsVisualTests` is a dedicated `viewsVisual=1` capture phase for all five read outcomes,
in EN/RU, both themes and actual 100/200% text. It uses the production Settings frame, collection
and native pager with controlled readers, waits for outcome/pager readiness, and verifies every
laid-out text line through current scroll geometry. Top/bottom PNG frames retain the exact producer
SHA, actual native density and viewport dimensions; these controlled samples prove rendering only.
`NativeScreenVisualOutput` writes this metadata and the existing receiving matrix's unchanged format,
rejecting reused directories, duplicate frames and incomplete frame counts.
Use the manual `android-visual` workflow's `suite=views` with an exact successful main APK producer.
Each 360/412dp job runs this phase alone; existing `standard` and `comparison` captures remain
separate. The bounded `android_visual_archive.py --kind views` validator requires all eighty
frames, exact producer SHA, locale/theme/font/outcome matrix, actual text-scale witnesses, matching
PNG dimensions and the dedicated archive namespace. A matrix proves captured controlled rendering,
not live private delivery, and still requires review of the frames.
`NativeProfileViewDeliveryTests` separately exercises actual generated JNI and first-contact
mail delivery between existing test peers: disabled/retired opening refusal, explicit View,
recipient readback with its own sending disabled, one-shot replay and no Like/chat/notice side effect.
Receive completions advance its readiness checks. UTC-day deduplication stays in fixed-clock core
tests; this runtime test does not assume the wall clock remains on one day. Execution belongs to
Android CI, separately from controlled rendering acceptance.
The independent `suite=updates` phase uses `UpdateNoticeVisualTests` with `updatesVisual=1`.
It renders the production update dialog with controlled core records for package/source offers,
pending dismissal, write failure and an actual controlled browser exception. Five additional
`update-notice-permission-*` outcomes render the production update Settings card inside the About
frame: allowed, blocked, pending launcher, failed launcher and failed permission query. Launcher
outcomes use the real ActivityResult registration with a controlled registry; no system settings
are opened. Each width requires 160 EN/RU/theme/font/top-bottom frames under
`files/update-notice-visual/<width>/`;
`android_visual_archive.py --kind updates` enforces the exact source, inventory, real native
text-scale witnesses and PNG/viewport dimensions. Its regression independently enumerates all ten
native dialog/permission states and rejects incomplete manifests at both widths. Geometry checks expose every text line through
current semantic scroll viewports and require both actions to remain visible. Run it with an APK
producer containing these fixtures; authored checks are not captured/reviewed evidence and do not
prove native persistence, live publication, OS notifications or update activation.
`UpdatePermissionResultTests` supplies a controlled ActivityResult registry to the production
permission row. It retains real launcher registration/disposal while releasing results explicitly:
a cancelled result must trigger an actual permission read, repeated pending actions cannot launch
again, and an old opening cannot consume results or launch into its replacement. Controlled
LifecycleRegistry transitions also verify foreground permission readback, visible query failures,
detached disposed observers and pending-launch admission preserved across pause/resume. These checks
open no system settings and do not substitute for actual Android permission enforcement.
Permission-row and search-recovery retirement tests capture the guarded application action through
`applicationClickKey`; a retained Foundation `OnClick` wrapper may access a detached Modifier node
before reaching application admission. A retired permission row also refuses failed-read refreshes.
`UpdateNotificationTests` requires immutable Activity pending intents on every supported device
(minimum API 31), with no version branch that could skip those assertions. It also checks that
opening the exact core-provided release URI adds no installer, identity or private payload.

The independent `suite=devices` runs `DeviceDirectoryVisualTests` with `devicesVisual=1`.
It drives the production Android device directory and revoke dialog through controlled read and
write completions, then captures 192 EN/RU, light/dark, 100/200% and top/bottom frames per width.
The `devices` archive validator verifies the complete source-bound matrix at 360 and 412 dp.
The separate real JNI linking journey verifies network revocation and profile isolation.

The independent `suite=activity` runs `PresenceVisualTests` with `activityVisual=1`.
It captures production list/header activity marks and the audience picker in the actual Privacy
Settings frame: active/unknown list and chat, matches/nobody/loading/read failure. Each width requires
128 EN/RU/theme/font/top-bottom frames under `files/activity-visual/<width>/`; the
`android_visual_archive.py --kind activity` validator requires exact source and actual native
text-scale witnesses. Unknown projections omit marks, loading forbids edits, and failed reads offer
read-only retry. The host has no identity/network owner or peer-photo loader, so these samples cannot
announce activity or fetch profiles. Capture/frame review complements the separate actual JNI
presence-delivery and lifecycle tests; authored fixtures alone do not prove rendered acceptance.

The independent `suite=recovery` runs `SearchRecoveryVisualTests` with `recoveryVisual=1`.
It captures the production search-hiding recovery card for review, busy confirmation, queued,
acknowledged, read failure, confirmation refusal, retry failure and the five typed review refusals.
Each width requires 192
EN/RU/theme/font/top-bottom frames under `files/search-recovery-visual/<width>/`, validated by
`android_visual_archive.py --kind recovery` with the exact producer and real text-scale witnesses.
Recovery uses the same completed remote tar and SHA-256-verified transfer as every native visual
phase. The collector regression exercises every archive declared by the capture runner; a passing
instrumentation test cannot substitute for its required archive.
Controlled callbacks retain busy states until capture finishes; cleanup awaits admitted completion.
Fixtures have no registry or credentials and cannot sign or contact a node. Actual JNI authorization
and manual review of these captures remain separate acceptance requirements.
`SearchRecoveryFailureTests` covers refusal, fresh-review admission and retry without re-signing.
`SearchRecoveryUITests` keeps the real editor/name field beside the card and checks that queued
completion and closing preserve unsaved inputs, while late callbacks cannot change an equal-coordinate
successor. These controlled UI tests complement existing core/FFI original-owner authorization tests.

Native receiving completion checks retain a recovery review prepared before setup finishes:
preparing another review after the pending link has been cleared is correctly refused. Publication
preview tests await their expected current row after the native draft read, before scrolling.
Activity recreation waits for the requested screen's current semantics after asynchronous protected
startup, rather than treating the Activity lifecycle acknowledgement as private-content readiness.
The profile recreation case requires its ready Profile label without dismissing a network wizard;
its original identity, wrapped-key and selected-slot assertions remain.
`AppLockStartupTests` restores saved private-content state with a distinct remembered startup owner,
while controlled read gates retain loading, protected-failure and retired-owner rejection coverage.
Lock-settings Back checks await the merged Account destination after both the UI button and native
Back dispatcher, with a fresh readiness deadline for each transition; transient unmerged nodes do
not establish completion.

Android native link journeys observe actual session completion through Compose `awaitSnapshot`.
Each transition retains its independent failure deadline and named stage; Compose drives queued
UI effects while native IO remains real. Blocking `Flow.first` on the instrumentation thread is
reserved for worker teardown after disposal. `ScreenReadinessTests` gates an actual LaunchedEffect
continuation to check scheduler progress without sleeps or guessed delays.
The instrumentation progress JSONL appends attempts to one file. Split records at each
`runner_started` before counting results or claiming first-attempt acceptance; a later retry's
success never replaces a primary failure, and an unfinished retry supplies no terminal result.
Desktop forwarding failure feedback sits after the selector beside its recovery actions.
After target rows render, the prototype waits for the browser's animation-frame callback and scrolls
the owning dialog to its measured end, including when Cancel already holds focus. The callback is
bound to that opening; repeated focus or scrolling during the mutation callback does not acknowledge
the changed layout.
The keyboard plan checks their current viewport geometry together; calibration moves the alert
back above the long list to require rejection, then restores it. Controlled admitted completion
retains the existing Escape refusal and mounted-view acknowledgement before checking feedback.

Desktop `checkLinkReview` drives the shipped dialog with controlled IPC completion. It covers
incomplete choices, native preview/save, separate resume, unavailable-photo retry, equal reviews,
identity retirement, and stale prepare/confirm responses after dismissal and equal-content reopen.
The captures include chosen values and the saved recovery state. No mock substitutes for native
field selection, existing-credential admission or link completion: those remain core/adapter and
native CI responsibilities. EN/RU 440/1280 and normal/200-percent source-bound native runs are
required before closing the desktop recovery acceptance.

Android receiving-screen checks use the real Settings frame, controls and retained-operation store
with controlled native completion. They preserve the exact reserved destination, require explicit
creation and disposition, and invoke captured application callbacks after disposal/equal reopening.
`ReceiveIdentifierTests` renders source/code/received/destination identifiers through those production
widgets in EN/RU at both text scales, checks real text density and viewport bounds, and verifies
fixed groups, raw accessibility text and exact system-clipboard values. The established link-code
copy tag stays stable while all identifiers reuse the shared display component.
`LinkReviewFailureTests` rejects a preview after all 31 explicit choices inside the actual receiving
Settings frame, acknowledges safe Back focus and the recovery relocation-completion signal, and
checks the complete error against the current viewport before any test-driven scroll.
Each recovery control is then exposed and checked with fresh bounds in EN/RU at both text scales. This covers preview refusal only; authoritative
confirmation refusal belongs to the separately retained enrollment state. Its typed notice and
existing recovery actions render beside the active form footer, or beside the reopen/saved state;
receipt-only outcomes keep their original notice. After the safe Back control reports actual focus,
the measured feedback container requests visibility using its full bounds, separately from the
action controls; focus alone is not a scroll completion signal. Changes to its measured size
retrigger the request without a guessed delay. A footer taller than its viewport need not fit
simultaneously: the full refusal is
checked first, followed by individual measured recovery-control reachability.
The phase-only `LinkReviewVisualTests` renders the actual complete comparison in the receiving
Settings frame: choices, preview, saving, typed refusal and unavailable photos, in EN/RU, both
colour themes and actual 100/200% text scales. With `comparisonVisual=1`, `sourceSha` and
`expectedWidth` instrumentation arguments it writes `files/comparison-visual/<width>/<language>`.
Each actual scroll acknowledgement saves a viewport; the scene can complete only when the saved
frames cover every laid-out line of every offered value. It is excluded from ordinary runtime.
External validation uses `tests/scripts/android_comparison_archive.py`: exact source, full matrix,
bounded archive paths, actual font density and union coverage of every required line must agree.
Photo frames separately expose each offered image or unavailable-photo retry control, with full
current viewport bounds; the validator requires those witnesses as well as text-line coverage.
Negative controls retain both edge frames while omitting middle lines or photo witnesses and
require rejection.
Use the manual workflow's `suite=comparison` to collect and validate this separate matrix.
`LinkReviewSaveRefusalTests` publishes each typed
native refusal before completing the admitted callback, retains all 31 choices, checks safe Back
focus and verifies that uncertain/unauthorized outcomes gain no ordinary confirmation or finish.
These checks establish presentation ownership; actual owner approval, enrollment, QR and runtime
acceptance require the separate real JNI journey and screen review. The receiving JNI journey also
remounts the production screen after installation: retired finish/open callbacks cannot act, the
exact original native receipt remains, and only the current control completes private-state import. Receiving prototype states run
`clients/android/prototype/receive-fixture-tests.js` after capture: typed refusal actions, code
visibility, activation prerequisites and busy disposition are checked before focus/reachability
calibration. Canonical Android capture validates layout and these browser contracts; it does not
run the desktop-only criteria audit or prove native transfer/enrollment.

Android `remove-offline` captures also run `remove-fixture-tests.js` after capture. It checks
that the translated uncertainty warning and all three actions are reachable using actual
scroll/focus completion, current bounds and hit testing, including enlarged text. Hidden,
covered and off-screen counterexamples calibrate the shared reachability check. Initial
viewport PNG images alone do not show the entire long dialog or prove native removal behavior.

`BirthDateGeometryTests` exercises the retained year, month and day at normal and doubled font scale.
It checks current layout widths, picker selection and relationship-goal menu reachability.

`LinkEnrollmentNoticeTests` exercises the production enrollment notices and controls in EN/RU.
Uncertain authorization, private-state review, revoked and unlisted outcomes remain distinct and
expose neither completion retry nor review refresh, including after a comparison was offered.
Neighboring transient failures and field-review requests retain their respective explicit actions.
These controlled presentation checks do not renew authorization or prove native enrollment.

`ReceiveVisualTests` is a dedicated rendering phase for the 25 receiving/setup prototype neighbors.
It uses the production receiving content and Settings frame, with core-produced invitation QR and
real isolated native keys; outcomes are controlled and no poll, network or enrollment is performed.
The matrix covers EN/RU, light/dark and 100/200 percent fonts, checks current paragraph/scroll
geometry and retains top/bottom PNG frames. It is excluded from ordinary instrumentation. The manual
Android visual workflow runs it before the real-IME phase, with a deadline renewed only by completed
cases. It retains partial receiving archives and requires exactly 400 source-bound frames per width;
owner/IME namespaces, wrong widths, links and incomplete inventories are rejected. Successful
collection does not replace inspection of the actual frames; native visual acceptance remains open.

Comparison prototype captures also run `clients/android/prototype/review-fixture-tests.js`: all
31 offered groups retain full source values; initial comparisons have no checked answers; photo
reference disclosure does not select a source. Explicit choices survive read-only preview and return,
partial choices cannot save, confirmation admits one transition, and retired editable owners cannot
change an equal replacement. These controlled browser fixtures do not establish native profile
validation, photo availability, device authorization or persistence.

The native comparison form has independent Compose checks for complete EN/RU values at normal and
200% text, unsigned-code/income preservation, partial/coupled groups and current viewport geometry.
Its actual application callbacks are replayed after an equal fresh opening. Confirmation uses its
completion promise with no required busy frame; preview/edit focus follows composition, window and
control readiness. Controlled photo completion after form retirement cannot publish old pixels.
These presentation checks complement the real two-phone JNI journey, which prepares an actual core
JPEG, transfers its references and invokes the original review thumbnail binding before unchanged
separate enrollment, private-sync and revocation assertions. They do not substitute for full screen
review or all recovery-policy branches.

The owner approval dialog handles its own IME insets with an inset-aware window and `imePadding`;
its fixed action row must remain above the real keyboard while the body scrolls. The real-IME test
retains full glyph/action containment at each selection and the original per-transition deadlines.
The code-entry heading scrolls with the editor to leave room for complete text lines at large font sizes.
The code field uses an external visible label and exposes that label as its accessible name.
The owner code editor uses the Material 3 label above the field and retains the native editable
text semantics used to set and observe selection. The glyph check prefers Android's character
bounds and falls back to the placed text layout with current editor scroll and Material padding
when Android omits them. Both paths check the full glyph size inside the live IME viewport.
A failure reports the editor's screen bounds,
visual line and cursor geometry, the screen rectangle reported at the start of each rendered
line, and the current editor and dialog-body scroll ranges and bounds. An incomplete capture also
saves a separate dialog PNG at the failed selection when the window remains available.

Android stale-callback checks capture the installed `applicationClickKey` action, rather than a
Compose `SemanticsActions.OnClick` wrapper: modifier nodes may reuse that wrapper for a new opening
or require attachment before invoking it. Identity durability acknowledgement uses that same exact
callback contract for replacement results and disposal. Profile sharing exposes the same application action used
by each real control; cancellation, duplicate admission and retired completion assertions remain.
The real foreground LAN-permission journey hides the IME through its actual Activity window after
text replacement. `ActivityImeTransition` listens for pre-draw/window-focus callbacks and completes
only when current insets show no IME, the window has focus and layout is settled. Each invocation
has its own failure deadline and removes listeners even on failure. The test then scrolls to the
check button using current layout bounds before clicking. Espresso root selection is not the
readiness signal: on modern Android its focus prerequisite can block the IME action itself.

Desktop identity smoke selects a real ready profile in `corrupt-pointer-pick` and injects an
unconfirmed directory sync after the shared registry replaces the selection pointer. The journey
checks the single acknowledgement, confirms the correct active profile in the inventory and
reopens that profile in `pick-restart`. The separate stale-response fixture checks that a notice
from an earlier operation cannot render over a later identity transition.

The iOS Main `ios-screen-evidence` artifact includes the missing-slot-key recovery
screen in the English and Russian identity persistence manifests. Each capture
requires the recovery message, a visible Retry control, the absence of Create and
a geometry receipt at observed Accessibility Medium.

The iOS Conversations artifact `ios-screen-evidence-conversations` contains
English and Russian `chat-forwarding` manifests. Each requires original PNG files
and geometry receipts at observed Accessibility Medium for the original photo
opened on request, the populated destination picker, and the forwarded text
and photo in the destination conversation. The same artifact requires web-link destination
domains in both `chat-link-hosts` manifests at observed Accessibility Medium.
The `sticker-import` manifests record the saved pack and the unconfirmed
import of a rejected file in both languages at the same text size.
The `private-profile` manifests cover a saved profile, the empty saved
collection, the saved private note and the mutual match in both languages. After leaving the note
editor, XCTest waits for `liked-1` to become ready before tapping it, so a saved round trip cannot
race the destination replacement. XCTest records the conversations loopback check as an activity
and reads the private-note save and clear status without hit-testing the status label. The native keyboard Done action clears the editor's actual
focus state. XCTest taps its identified control before Save and after later editing, waits for keyboard
absence and then reveals the next control without clipping the profile viewport. Before removing the saved profile, XCTest confirms the list
is expanded and opens it only if necessary. The `chat-actions`
manifests cover the renamed and muted row, the local clear status and the block
outcome in both languages.

iOS loopback setup and profile draft save use one accessibility snapshot per
readiness observation to check button identity, enabled state and geometry
before tapping Continue or Save. Their existing completion checks run after the tap.

The shared Desktop Search smoke selects a localized country by its visible name, verifies the
ISO query value and locality suggestions, and resets the picker to **Any** without a country
condition. The iOS Search button and employer notice use explicit vertical sizing. The notice also uses
primary text on the opaque system grouped background so native contrast and Dynamic Type audits
do not depend on an implicit form row. The iOS Search artifact requires the initial form, sampled
results and the country filter offered after sampling, in EN/RU at observed Accessibility Medium.
The native Search journeys tap the settled entry and wait for the Saved Profiles control
before scrolling to the search form's submit button and tapping its settled frame. After
submit, the test reveals the row that matches the finished status. It keeps checking current
form geometry during completion so a scroll reset can be recovered within the reveal deadline.
The iOS country picker has an inline text filter. The profile and search place journeys select
Germany from the filtered list and wait for the picker and its keyboard to close before editing
the place.
The iOS Profile artifact also requires the withdrawal refusal with the visible
Retry control, in both languages at observed Accessibility Medium. Profile setup
checks the entered loopback address, waits for the connection check to leave its
ready state, and uses separate deadlines for the compatible response, keyboard
dismissal and activation before continuing to the profile. The localized publication evidence tests
wait for preview navigation before revealing its disclosure.

Received-message prototype actions use the existing spacing token separately from compact message
metadata. Empty received-menu holders are hidden; the normal/enlarged layout validator checks the
actual control separation without allowances.

Desktop forwarding adds nine families beyond the original 99-family matrix. Keyboard calibration
reopens the real static picker and requires a fresh owner, ignored retired choice and unbound old
pagination. The admitted-send frame checks disabled actions and Escape refusal, then acknowledges
a controlled failed completion before the normal GDK focus/radio/Escape-restoration audit. It never
cancels backend work or exempts the ready state from existing keyboard checks.

Native desktop Settings smoke captures the actual blocked and passed panels after their initial
load completes, before replacing their rows with pagination/error fixtures. These named capture
points run the existing text/accessibility checks on the synchronization hints in all desktop clients.
The focused `settings-moderation` step runs independently in EN/RU on all three native desktops.
It checks that Privacy settings opens the language-matched project guide only when selected.
The native IPC receipt returns the exact URL without launching the browser in the smoke fixture.
The step also checks unchanged privacy preferences and rejects unsupported IPC languages.
Android records the Compose URI handler calls and verifies the link from the Settings route.
The iOS main shard records the SwiftUI open action after navigating to Privacy in EN/RU.
Linux additionally retains the loaded panels at 440/1280 widths in a fresh `moderation-shots-*`
directory; a receipt binds all eight required PNG files to their hashes and the executable hash.
Missing or empty captures fail the exposure. CI uploads this directory with native diagnostics.
Linux captures the visible WebKit surface and checks its dimensions before saving each PNG.

Native desktop received-view capture cases exercise loading, populated, empty, initial-error,
retained-error, no-query-match, next-page and profile-return states in EN/RU, both themes and
measured 100/200-percent text. Linux retains all 128 required 440/1280 PNG files in a fresh
`received-views-shots-*` directory with source SHA, executable and image hashes. Other desktops run
the same actual-pane accessibility checks without the Linux capture tool. Held callbacks and
controller completion signals establish states; capture evidence still requires rendered review.
The Linux capture drives the actual webview with X11 Tab, Return and Space events via `xdotool`.
It waits for trusted focus and activation events before asserting paging and profile return.
The desktop publication capture rechecks the accepted version, unsaved editor text and status
visibility after the accessibility audit and each native resize, immediately before the snapshot.
The capture scrolls the status into view at each size before asserting full containment.
An editor input event leaves the accepted-publication notice visible while newer edits are pending.
The smoke releases an older background search response after publication, then sends a fresh
response without a published version. Both must preserve the accepted version and unsaved input.
The recovery metadata refresh also preserves the accepted notice when its readback has neither a
published version nor a hidden profile.

The Rust loopback test drives the generated publication API through an immutable review,
refused consent, a changed draft, saved proof, and a signed version-one readback after reopening.
The shared iOS publication fixture waits for the exact saved-draft status in English or Russian
before touching consent switches.
It checks that an old, foreign or already accepted review cannot publish another version.

The Android draft journeys wait for the public-disclosure row before reading the reviewed
preview's age and place. Preparing the reviewed snapshot runs outside the UI thread.

The Android publication failure test retries with fresh confirmations and verifies the second
refusal with no active network. It closes the dialog and cancels the saved attempt from the editor,
waiting for the pending cancellation action to disappear. The Android lifecycle test confirms a
publication on a fresh identity and waits for progress under an unreachable proof target. The
instrumentation runner force-stops the app on that signal. Reopening on the fixture node's normal
target shows the signed version-one readback without another confirmation. A further restart
checks that the journal has no retryable job and the accepted version is still one.

The iOS employer test drives Any, Same and Exclude from the native picker and checks the local-only
notice. Its sample contains three signed fixture profiles and uses the same Rust employer predicate
as ordinary search. A separate iOS place test publishes two verified profiles for different German
cities to the owned loopback node. It selects Berlin's absolute GeoNames ID, verifies that the node
sample narrows, and checks the place name on the opened profile. Release builds omit these fixtures.
The iOS interest journey publishes text with mixed case, surrounding spaces and a decomposed
accent through the profile editor. A second identity queries the same node, checks that a
nonmatching interest returns no rows, then opens the match and reads its canonical interest. The
unrelated-save restart journey uses an upward reveal when returning from interest rows to the name
field, so the unmaterialized target cannot be chased in the wrong scroll direction.

The iOS publication restart test refuses dispatch after saving the actual reviewed job. Relaunch
clears the fixture refusal, and the foreground worker produces the signed readback without another
confirmation. A separate iOS journey waits until the proof cursor advances under an unreachable test
target, terminates the app, and checks for version-one signed readback on the same identity at the
fixture node's normal target. The readback renders the public preview rows from the accepted snapshot.
The accepted version stays visible while later edits are pending, including after a local save.
The Hide action clears the accepted readback.

The native iOS debug CI enables `DYAPP_IOS_UI_FIXTURES=1` for Swift binding generation, the
linked Rust core and XCTest. The legacy search Hide fixture creates a fresh isolated identity
with existing chat credentials and uses the Rust store to seed its old withdrawal. Its active
network points to the CI loopback listener that never completes the peer handshake. The UI
test dismisses the review, relaunches the same slot, and checks that confirmation saves a pending
request while offline. Both EN and RU run at the Accessibility Medium text size and check full
visibility of the controls and queued status using the current viewport. XCTest retains the
confirmation and queued-state screenshots for visual review. The English case also retries
offline and verifies that the original owner remains selected and the UI reports that saved data
was retained. Release builds omit the fixture entry point.

The debug safety-number camera denial fixture exposes the camera action on simulators without
scanner hardware and returns a denied result without asking for system permission.

The iOS appearance test fixture exposes the stored appearance mode and the effective light or
dark appearance in the debug app overlays. XCTest waits for both when verifying relaunch.
The Launch iOS CI shard writes English and Russian as simulator preferred languages after boot
and verifies the saved order. XCTest follows the DYApp row if iOS opens the Apps list, using
the list's search when the row is outside the viewport. It waits for the requested language
option before selecting it.
The paired-device approval fixture runs the other device's registry and node operations on a
blocking worker. It releases the publication review's chat lease before reopening the session
to publish. XCTest waits for the receiver's Check button to become ready after approval.
The divergent-profile fixture completes enrollment through the node, then restages the
original pending link and edits the local draft. The comparison's source labels and values
wrap at the current width to keep their full text readable at enlarged sizes. The receiver
is already on the published device list when the test exercises the private save and explicit resume. Release builds
omit the fixture. The conversations shard runs the altered-invitation scenario to keep
the main shard within its test budget.

The iOS incoming-like peer fixture publishes a public name so the chat header and list can
exercise the contact trust label attached to a public name.

The iOS identity setup capture records the initial receive control in EN and RU at observed
Accessibility Medium. After acknowledging the persistence warning, the same test captures the
loaded network setup form once Save Draft is visible and enabled. It then submits an invalid
address through the network check, verifies the localized result and disabled Continue button,
and captures the resulting row.
CI requires the original screenshots and measured geometry with the matching locale for each state.

The Apple chat photo download menu gives the selected policy its own wrapping row below the
section label. The EN/RU media-cache journeys assert the full selected text at observed
Accessibility Medium and attach the original policy screenshot and geometry.
The iOS simulator fixture fails the first media-cache read and the first edit. Each journey
checks that the localized failure text names the enabled recovery button and uses that button
to reload before continuing with the ordinary cache settings checks. Budget entry waits for
field focus, taps the enabled localized Done key, then waits for the keyboard to disappear
before saving.
Those journeys also capture the blocked message-notifications state. They wait for the recovery
action and check that the localized message and its enabled button are fully in view together.

At accessibility text sizes, the Apple profile editor places each scale label above its picker
so the selected value has the full row width. On iOS the public profile preview uses a short
navigation title while the editor keeps the explicit preview action label.

The identity persistence warning is displayed above navigation so the acknowledgement remains
reachable while the selected identity's screen loads. The iOS evidence captures EN and RU after
checking the rendered button's
SwiftUI text size is Accessibility Medium. The attachment records that size and the measured
button and viewport frames. The CI exporter requires both the measured geometry and the observed
text size before recording the evidence hashes. Acknowledging the warning must preserve
the selected Peer ID.

The prototype keyboard fixture calibrates requested switcher visibility against both the real
visible menu and a controlled hidden sidebar. It must reject all three missing identity actions;
frame readiness and current hit testing establish exposure without fixed positions or delays.
Calibration fixtures temporarily suspend prototype URL updates while retaining the real DOM/focus
transitions; WebKit limits rapid history writes independently of UI readiness. A 128-transition
counterexample checks that the URL stays unchanged and ordinary URL navigation resumes after a
controlled rejection. Fixture cleanup always releases this scope, including setup failures; normal
keyboard walks and prototype navigation keep their URL updates.

Offline native chat fixtures that establish several conversations must pass distinct interaction
event IDs per author. Reusing an author/event pair for a different peer correctly fails with
`InteractionConflict`; `establish_with_event` makes the fixture's distinct events explicit.

Android prototype snapshots include nine forwarding states. Their browser checks live beside the
prototype in `clients/android/prototype/forward-fixture-tests.js` and are not packaged in the APK.
The static controller lives with shared HTML-prototype assets at
`clients/desktop/prototype/forward-fixture.js`; Android browser tests remain beside Android.
The static forward opening owns abortable listeners, including collection navigation; retirement
removes those bindings. A controlled browser check requires navigation before abort and no work after it.
Desktop outcome-to-source navigation restores the original peer, header/avatar and presence visibility;
its reopening calibration checks both sent and queued outcomes before exercising retired callbacks.
Run the on-demand `prototype-review` workflow with `platform=android` for the complete Android
inventory and layout checks; its default `platform=desktop` retains desktop capture and criteria.
The artifact records the selected platform, exact source and input hashes. Android owner-approval
prototype checks preserve the original public owner/code, distinguish read-only preparation from
admitted sending, retain partial-delivery uncertainty after expiry and use the shared current-geometry
control reachability checks. These static outcomes do not prove native authorization or delivery.
Ordinary APK CI does
not execute the HTML-prototype capture. After capture, browser checks verify
state-specific admission, received-menu permissions and destination-only history/avatar. Each ready
dialog snapshot also checks the actual 32+8 pagination, full-ID search, retained selection across
pages and rejection of callbacks after a synchronous leave-and-return transition. These checks
use DOM actions and completion callbacks; they do not stage native messages. After capture, each
applicable Forward/Cancel/read-retry control must accept focus, scroll into the current viewport and
pass center hit testing with its full live bounds inside the viewport. Intersection/scroll/resize
signals and a fresh per-control failure deadline establish readiness. Controlled hidden, covered and
fixed-offscreen mutations calibrate rejection, then restore the original node and presentation before
selection/retirement checks. Synthetic `.click()` alone is not evidence of physical reachability. Native forwarding
and receiver-history evidence remain separate requirements. The registered-shell JNI forwarding test
reads the clickable chat header in the unmerged semantics tree, preserving its exact target assertion.
It observes either target readiness or the existing refusal notice; refusals expand that dialog's
native details immediately, and noncompletion retains scoped header/dialog text. The original
transition deadline and actual receiver checks remain. The production-dialog Compose test
also requires a controlled precommit send failure to retain its selected destination and draft,
then allows exactly one additional forwarding-call attempt after an explicit retry.

`ChatFormOwnershipTests` renders the production remembered form and replaces either its peer or
the actual opened identity while retaining equal slot/owner identifiers. It requires a fresh form
with no carried draft, edit, deletion, rename, confirmation or pending flags. Recomposition and
SideEffect completion, rather than a delay, establish the new owner before assertions.

Shared visible-chat admission tests keep the existing own/blocked/unknown error order, all known
conversation phases, exact owner/peer projection, no writes and propagated storage failure.
Native Clear-target tests cross the public export, reopen its store and recheck refusal after the
peer is blocked; the earlier target record never authorizes a later Clear. These tests do not
replace Android target/consequence rendering and stale-dialog callback acceptance.

Desktop and inherited prototype withdrawal warnings use the same unconfirmed wording as Android;
a missing acknowledgement cannot establish that no node accepted a remote write.
The native profile-removal journey checks the complete unconfirmed-withdrawal warning and its
text layout before exercising Retry/Cancel, then verifies normal removal after network recovery.
The separate Remove anyway path retains explicit local key/data-removal acceptance. Resource copy
must not promise a fixed remote expiry or claim that an unconfirmed completion proves no node
accepted the withdrawal. iOS uses the same unconfirmed wording. Its native profile journey checks
signed readback before confirmed withdrawal/removal. A separate controlled withdrawal failure checks
retained identity, the warning, Retry, Keep and explicit Remove anyway across restart, with the
production device-owner gate admitted by `--device-passcode`. Retry and Remove anyway reveal
from the noninteractive offline warning so action buttons cannot intercept the scroll drag. Retry waits
for the warning's new completed-operation revision, rather than matching its already visible text.
Offline choices render inline in Settings, so no alert-dismissal delay is involved. These authored
journeys require actual `native - ios` execution; Docker lint does not establish runtime acceptance.

The native linked-media protocol regression first establishes a matched chat containing a valid
JPEG and decoded WebP sticker, verifies both protected node blobs and recipient mixed-history
rows, and only then enrolls the extra device. The public native receiver must join, receive
subsequent text and reopen with no earlier photo/sticker rows or cached originals. Original
protected blobs are checked again after enrollment and reopening so data disappearance cannot
make the absence assertions pass. Existing linked-text, idle-revocation and third-own-group
protocol cases remain separate. The test requires core protocol CI; source checks alone do not
establish its runtime acceptance.

Localized Android Compose fixtures use `LocalizedTestContext`: provide the selected context,
configuration and `LocalResources` together, plus the desired current density/font scale.
Capture the real Activity's `LocalActivityResultRegistryOwner` before replacing its context and
provide that same registry inside; a configuration context alone is not an Activity registry owner.
Keep locale-specific text/description assertions and actual geometry checks; do not turn a missing
localized node into a timing retry or accept a different language. This helper also covers
localized full-screen fixtures that can open a system picker. Key its configured window host by
configuration values, font scale and parent window, rather than a caller's Context object identity:
fresh equivalent locale wrappers must not dispatch repeated configuration changes. The native
regression retains the actual configured host and dialog draft across those equivalent wrappers;
separate scale witnesses still require real font changes to reach platform Dialog windows.

`EmployerFilterTests` exercises the Android Compose choices and local-only visibility notice.
It checks that the company text and each selected choice produce the expected shared search filter.
`EmployerSearchTests` publishes a profile without a company on the local node and checks that
matching a named employer hides the row while excluding that employer restores it.

`SearchIntentTests` verifies that admitted native conditions, employer and mutual choice remain
unchanged after every form field and offered list are edited. An admitted validation failure
remains a failure after later correction; a captured mutual choice still requires the actual
saved own gender and exact age. These snapshot tests do not establish callback/operation lifetime
safety. `SearchPresentationTests` controls backend readiness and completion independently,
including work that returns after cancellation. It checks duplicate Run admission, retained
Run after equal-looking failure, old Cancel against a successor, late offered-field installation
and retired-owner completion/admission. Assertions wait for the actual coroutine job completion,
not just a callback-internal finally block. Native lifetime and real query acceptance remain
separate from this presentation-controller scope.

Checked shared-search tests match canonical Unicode interest conditions against actual profile
tags, preserve punctuation, reject invalid nonblank offered tags without a partial query, and
ignore invalid hidden fields. Native adapter tests retain condition ordering/payloads and map
only offered invalid interest input to the field-specific failure. Android query/UI acceptance
requires device execution. `SearchInterestTests` crosses generated JNI for canonical Unicode,
punctuation, offered-invalid refusal and blank/hidden omission, and renders the actual filter form
to verify offered visibility changes retain raw input without applying hidden conditions.
`NativeInterestSearchTests` publishes actual slot-owned profiles through the existing suite node,
obtains its offered fields and queries a unique canonical tag using decomposed/uppercase input.
The verified result must contain only the expected peer and its complete saved tag list. A distinct
nonmatching tag is accepted as empty only after a complete, nonpartial, failure-free native search;
expired deadlines never establish absence. Each transition advances on a real completed search.
This test requires device CI and the existing suite node; it does not make Android a network node.

Shared multiline-interest tests cover CRLF/blank lines, punctuation, canonical Unicode, preserved
duplicates, exact count limits and invalid-tag refusal without partial output. Native adapter tests
compare advertised limits against actual parser admission at each boundary and distinguish clear
from invalid input. Native parsing alone does not establish Android editor/persistence/search acceptance.
`NativeProfileInterestDraftTests` checks optional JNI record roundtrips, unrelated-save preservation,
explicit clear after reopen and another owner's retained tags. `ProfileInterestEditorTests` checks
native canonicalization, blank clear, untouched-field omission and whole-save refusal. Its controlled
late-save case retains newer input and then persists an explicit undo of the completed older write.
`ProfileInterestUiTests` exercises actual editor save/reopen/clear and invalid-input recovery through
MainActivity. `ProfileInterestRowsTests` exercises the actual shared public/preview rows, preserving
punctuation and duplicate order and distinguishing an interest-only profile from an empty one.
`InterestGeometryTests` renders the actual editor/search fields and public rows in the production
theme at EN/RU normal/doubled font scale. It checks full labels, native-limit hints, a long multiline
input and public tag list using current text layouts and viewport bounds. Device CI execution is
required; component geometry does not replace full screen/keyboard/owner review or network search
acceptance. `DismissibleTagsTests` covers empty input and 32 unique 64-character interests, 48dp close targets,
full localized descriptions and Enter/removal with focus restored to the input. `EmployerFilterTests` checks
the separate company label, close description/target, removal and editor focus. Restoring a full visible Remove
button or omitting the close semantics fails these regressions. `ContactLabelTests` checks local/ID fallback,
verified/null and rename updates, exact single-node localized semantics and dark-theme viewport bounds at
font scales 1x/2x. The helper receives `ContactNameView` directly rather than parsing visible prose.
iOS `ContactLabelEvidenceUITests` checks exact English accessibility labels at normal size and exact Russian
labels at AccessibilityM in dark appearance for verified, unverified and local fixture rows. Chat heading and
collection callers pass the structured `ContactNameView`; plain labels remain limited to confirmation/metadata.

Native privacy preference tests use real offline ChatSession/Store fixtures for default values,
per-field independence, reopen durability and another identity's defaults. Unsupported flag formats,
invalid values/lengths and a database-triggered write refusal must propagate errors without
repairing the stored value or changing adjacent preferences. Generated bindings, Android controls
and real governed signal delivery require their own CI/runtime evidence.
`PrivacyPreferenceStateTests` covers unknown/read-retry, pending duplicate admission, unconfirmed
write/readback, disposed-owner completion and equal fresh read revisions. Presence uses this shared
presentation guard; its existing controlled Compose scenarios retain their original assertions.
`PrivacyPreferenceSwitchTests` invokes the actual application callback to test unknown views and
read-only retry, committed-but-unconfirmed receipts, and pending typing with owner replacement.
Counters are checked outside caught callbacks; controlled completion signals avoid guessed delays.
The existing production-Activity receipt persistence/recreation test remains unchanged.
`NativePrivacyPreferenceTests` crosses the actual registry/Keystore/generated JNI boundary through
production preference adapters and an independent direct native field snapshot, so a paired
getter/setter swap cannot pass. Independent changes preserve presence/notices, another selected
identity retains its defaults/selection, and reopening restores the edited values. Each native
read/write gets its own failure deadline; no node or Activity is needed. Device CI must execute it.
`NativePresenceDeliveryTests` separately uses two actual clients on the suite-owned node: mutual likes,
hidden sender refusal before first disclosure, explicit send and authenticated receive, retained
incoming marks while hidden, no automatic reciprocity from receive, and explicit reverse send.
Receipt advances only on completed native mailbox passes; common injected-clock tests retain
throttle/expiry boundary coverage. Foreground-lifecycle and rendered UI acceptance remain separate.
`PrivacyPreferenceGeometryTests` renders the actual three preference components in the production
theme at EN/RU normal/doubled font scale. It measures complete labels/hints against live row and
viewport bounds, then controlled read failures and retry-button text/bounds. Every retry must
restore a known enabled row without any write call. Component geometry requires device CI;
full Settings navigation/Activity review remains a separate acceptance scope.

Debug-only `MailNoticeProbeService` observes actual framework start/stop/completion and attempts
at OS notification posting without replacing registry selection, native receive or posting.
The attempt carries the original admitted slot/peer and a notification copy, after foreground and
OS-permission gates. Observers must only record signals/data: they run inside native ownership and
must not reenter RustBridge. A zero attempt count is meaningful only after verified job completion;
an expired deadline never proves that no notification was attempted. Actual OS-post integration
acceptance remains separate from these observer hooks.
`WorkerStickerNoticeTests` uses owned registry slots and an independent native sender on the suite's
real node. It registers an accessibility notification-event listener before scheduling the debug
service, checks the actual private/public OS payload in Text/Name/Fixed modes and original slot/peer,
then verifies exact sticker receipt without saving a pack or retaining an image original.
Muted and notification-off cases require native job completion, zero observed post attempts and
the exact received sticker; an absence timeout cannot pass them. After the recipient withdraws its
like, the still-unaware sender submits a sticker accepted by the node; the completed worker must
keep the chat non-open, reject that exact sticker and attempt no notification or media retention.
Unlike an eligible text request (which may produce a fixed notice), non-open sticker bodies are
acked and dropped by the core; the core receive tests separately assert inbox consumption.
The fixture restores the previous identity inventory. It requires CI/device execution, notification
permission and no live Activities; periodic/Doze scheduling remains separate. Cache/no-save checks
prove no persistent media side effects; they do not measure network requests.

Shared own-message preflight tests retain desktop full-key/live-text/delete-only sticker cases
and real Store coverage for colliding authors, media kinds, blocking and cleared history. The
original desktop regression assertions remain and their argument helpers borrow items for the
common matcher, including all original author/group/ID/kind counterexamples.
Native sticker-delete boundary tests check exact selection and no writes before transport,
including a valid own selector reaching an intentionally absent network and unchanged text-only
compatibility. Desktop smoke expires the isolated sender’s uploaded sticker media through
`tests/scripts/sticker_media_fixture.py`. When the core reports unavailable sticker media, iOS keeps the emoji and pack name
visible and presents `msg-sticker-error` alongside the manual load action. The iOS sticker journey pauses the fixture peer before it processes pack requests,
captures the waiting state with geometry evidence, and explicitly resumes the peer before checking save.
The fixture expires uploaded media on the loopback test node before allowing the test to load it.
XCTest captures the resulting fallback before requesting the pack. The saved-pack journey
returns to the recent stickers list and reopens the pack before sending. The Docker Python test
runner adds `tests/scripts` to `PYTHONPATH` so tests that load the runners by file path can
resolve the shared fixture.
`NativeStickerPackUiTests` requests a real peer’s pack from the production chat,
expires the sender’s attachment on the isolated emulator node before opening the chat, observes
fallback and waiting before processing the request as the sender, and resends from the saved
sticker picker. Its manual load invokes the production application-click action on an idle UI,
so automatic image completion cannot retire the touch target before injection. The test checks the
received pack ID and frame digest on the other peer. `NativeStickerPermissionTests` sends that same pack
from the real app owner to two contacts, cancels in one native chat and confirms in the other.
Read-only queries on the isolated client databases identify each request by its exact outbox and
inbox keys and check the matching permission and response. The contact whose permission remains
also saves the requested pack. iOS drives the same native confirmation in the conversations shard.
Its simulator-only fixture signals completion after matching the test slot’s inbox entry and
permission, checks the other contact’s permission, and completes a real late save after Cancel.
Native Desktop uses the same pack in the third contact’s chat after completing the normal
sticker exchange. The runner reads the disposable slot databases in read-only mode to check
the delivered request by mailbox and envelope ID, and the changed and retained permissions.
`NativeStickerExchangeTests` reuses its real peer pair for own deletion, foreign and
duplicate refusal, remote removal after native receive completion, and retained original sticker/packs.
`StickerDeletePresentationTests` controls Cancel/reopen tokens, duplicate admission, precommit refusal
and noncancellable completion after retirement. `StickerDeleteUiTests` drives actual own/foreign
history rows, the Delete-only menu, Cancel/reopen and identity retirement, exact selected keys and
committed duplicate rejection with an unchanged composer draft. `StickerDeleteGeometryTests`
renders that same history/confirmation with long literal pack names in EN/RU at normal/doubled
font scale, scrolls the complete explanatory text, and checks full action labels and live dialog
bounds. Cancel must leave both the delete-call counter and composer unchanged. Actual JNI/UI
execution remains required CI proof.

Common received-pack control table tests cover current phases and failures, both retained and
absent generations for failures, exact order and unchanged controls across zero/maximum retry deadlines.
The desktop controller test deliberately supplies controls that disagree with its former state
rule, retires an old button and rejects an unknown control while retaining the known pending
caption with read-only recovery; all original quota/fresh/conflict/focus
assertions remain. Native request-status integration tests also check controls on actual New/Waiting/Downloading/
Fetch-failed/Saved transitions. These require native CI; formatting alone does not prove execution.

Sticker request/status and manager/page snapshots use referential state policy because their
object identity admits callbacks. An equal fresh native value must replace the old object;
`SavedStickerSnapshotTests` verifies that an old page callback cannot trigger another read.

Android `SavedStickerPresentationTests` controls cancel/duplicate removal, uncertain unlink
readback, retired picker tickets and closing during noncancellable URI reads. Confirmation tokens
are unique per opening: a callback captured before Cancel cannot confirm a reopened dialog for the
same entry. Import admission
occurs only after the owning opening observes read completion; known pages remain visible but
not editable when readback fails. The native adapter uses registry-owned removal without opening
a media key. The reusable manager dialog shows bounded pages and a selectable full-ID removal
confirmation. `SavedStickerManagerViewTests` checks same-prefix IDs, Cancel/reopen retirement,
exact core cursors and retired page callbacks via semantic completion signals. The production
shell hosts Settings → Photos and a common manager route with per-opening picker registration.
`SavedStickerManagerHostTests` drives the real OpenDocument registry contract, Android file-stream
reading and native byte-budget export with controlled results: old/new openings have separate
request codes, and only the current file bytes may reach the save adapter. It also checks retired
identity navigation. `SavedStickerGeometryTests` reuses the actual manager fixture in the production
theme, with long literal Ready names and unreadable entries at EN/RU normal/doubled text scale.
It scrolls full explanatory text and the selectable complete PackID, checks current dialog-relative
action geometry, and requires Cancel to preserve the selected pack with zero remove calls.
Native TAR validation/storage and actual rendered/device execution remain separate CI proof.

Android `PickedInputTests` checks empty/exact limits, fragmented provider reads, partial-read
failure propagation and oversized input rejection after at most one extra byte. The OS reader
uses core-provided budgets; it performs no archive, image or quota validation. Photos reuse this
reader with their existing native budget and localized too-large/unsupported errors.

Android `StickerPackPresentationTests` controls native-like request completion and readback:
uncertain application followed by failed read retains the known intent and disables mutation;
read-only retry installs the current generation; retired/same-token status callbacks and duplicate
admission cannot submit. Explicit completion gates have separate failure deadlines. The request
presentation controller and Compose controls are wired through production ChatFeed and the shared
saved-pack manager. `ChatStickerPackRouteTests` drives chat-to-manager navigation, close/readback and
mailbox-revision status replacement. `StickerPackControlsTests` checks authoritative projected actions,
retired-owner navigation, pending caption retention and read-only recovery. Button coroutines
start undispatched to admit an operation before the next captured callback can run.
Actual instrumentation execution is required independently of source lint.
`SavedStickerStateGeometryTests` drives the production saved-pack manager in EN/RU at normal/doubled
text, holding read/import completion explicitly. Busy controls, retained-page read failure and
read-only recovery, added/already-saved and failed import notices use current layout/viewport bounds
and external attempt counters. The controlled import bytes prove presentation only; real TAR and
quota admission remain native-core/host tests.
`ProfileShareOpeningTests` retains actual dialog callbacks across Cancel and equal-content reopening.
Only the current opening admits a send once; retired Cancel, Open Chat and completion callbacks
cannot alter a successor or unlock its pending request. Successful/queued commitment admits only
navigation to its exact destination, while current refusal permits an explicit retry.
`ChatPhotoGeometryTests` exercises the production photo bubble in EN/RU at normal/doubled font
scale: explicit stranger reveal, held download, failure/retry and actual PNG decoding. Completion
signals and external request counters separate phases; complete label layouts, current viewport
bounds and decoded image aspect are checked after scrolling. This presentation fixture does not
replace the independent native photo transport/cache tests.
`StickerPackGeometryTests` renders the production request widget in EN/RU at normal/doubled font
scale with long literal pack names. A controlled held read checks the disabled checking presentation
before releasing it and awaiting loaded UI completion. Loaded cases check complete status/warning
layouts and current width, and scrolls actions fully into the current viewport. A supplied full
control list exercises every label without duplicating native eligibility; failed readback retains
the known caption and leaves only read-only recovery. External write counters stay zero.

Android `StickerPickerPresentationTests` controls equal-content choice replacement, duplicate and
late sends, typed Queued commitment, native cursors and Back through a failed read.
`StickerPickerNavigationTests` covers exact-opening/manager-revision return and a chat that stopped
allowing composition. `StickerPickerComposerTests` uses actual `MediaChatContent`, editable/held
text drafts and the real saved-manager route with controlled native projections: sticker send stays
standalone, old buttons cannot send after manager return or identity replacement.
`StickerPickerGeometryTests` measures wide/tall thumbnails, full labels and current dialog bounds
in EN/RU at normal/doubled font scale. It scrolls semantic targets and uses live bounds, without
coordinate guesses. These require SDK/device CI; the real-node native sticker scenario separately
proves backend pack authentication, send, recents and hidden controls.

iOS `NativeSavedStickerCollectionTests` imports 33 valid TAR variants into a real slot,
reads both native cursor pages, and checks persistence after reopening the registry.
It opens the sole pack from the second page and checks its name and sticker, then removes
that exact Pack ID in the owning slot. Rejected input preserves the collection.
The two-language sticker exchange also checks that cancelling removal leaves the received
pack available before confirmation.
The picker binds file selection, list reads and removal to the opening's identity.
The initial collection read uses the same admission as manual reloads, so it cannot overlap
an import and replace its updated results.
A hosted XCTest delivers stale import and removal callbacks after an owner switch,
then reopens the original owner and checks that neither collection changed.
`ChatsUITests.testSavedStickerFileImportSurvivesRelaunch` selects valid and invalid
TAR files from the system picker, checks that rejection preserves the saved pack,
and reopens its sticker after an app relaunch. It cancels removal once, then confirms removal
for the same full pack ID and waits for the collection to drop the pack. XCTest waits up to 30
seconds for observable
system-picker controls, selects the file cell and waits for the picker to dismiss before checking
the import result. The conversations shard runs this scenario. Debug uses the app's local Files
folder to supply both input files.
On an unconfirmed read, import or removal, Retry reloads the collection.

Android `ChatStickerImageTests` checks actual Bitmap alpha/channel conversion, rendered aspect and
localized accessibility labels. Controlled native-like completion gates cover duplicate manual
requests, replacement owners, retired callbacks and failure/retry. Both old and successor reads
have external call-count assertions, so caught callback failures cannot hide redirected work. These tests retain complete
message keys and observe semantic outcomes with per-transition deadlines; SDK/device execution
is required separately from strict source lint. Pack-management and background-notice acceptance
remain separate required slices.

Android `SlotsTests` checks fail-closed presentation and projection labels; removal lifecycle
eligibility cases live in the common `identity_slots::removal_policy` table test. Core registry
review tests retain a real shared lock during key reads and cover denied/missing keys, stale Peer
IDs, duplicate-key warnings and unchanged selection/files. The exported registry fixture and
`NativeSlotsTests` cross the actual FFI/Keystore boundary for ready and cleanup hints and wrong-peer
review refusal. Their SDK/device execution is required in CI; standalone pure-policy/conversion
checks do not prove registry locking or native binding generation.

`RenameDialogGeometryTests` renders the native private-name dialog in EN/RU at normal and doubled
font scale, exposes every label/hint line using its measured bounds and checks complete layouts/current
dialog bounds. Floating-label clearance follows its actual measured height. The shared native geometry
helper selects a vertical scroll ancestor, skipping single-line inputs' horizontal scrollers, and waits
for each line's visibility with a fresh failure deadline. Save/Cancel remain outside the scrollable fields; cancellation invokes no save,
and an empty name still reaches the save callback. Device execution is required separately from
source lint and WebKit prototype captures.

`LocalCollectionViewTests` exercises the actual shared-core FFI projection from Compose: 70 local
entries mount as 32/32/6 rows, full-target search finds a last-page entry, clearing search returns
to the first page, and a captured navigation callback cannot change a replacement opening.
Controls scroll to their current bounds; row readiness uses semantic completion signals. These
test sources require native CI execution; source lint does not establish device success.
`CollectionRowGeometryTests` renders the production identity/people row controls in EN/RU at
normal and doubled font scale. It checks complete identifier/action text layouts, actual current
horizontal containment and action placement below the identifier, without fixed tap coordinates
or guessed row heights. Execution on Android remains required.
`IdentityCollectionStateTests` controls read admission/completion with a future and per-transition
deadlines: failures preserve the known snapshot, successful retry replaces it, concurrent refresh
admits one read, and a retired owner's completion or selection cannot publish. Existing
`IdentitySettingsTests` still checks confirmed active/non-active removal through the real registry;
its non-active row lookup now uses the complete displayed Peer ID.

`LanguagePreferenceTests` covers arbitrary catalogue size, legacy enum-name matching and explicit
system/removed-choice fallback. `LanguageCatalogTests` reads the actual packaged XML inventory and
checks canonical tags, readable autonyms and exclusion of generated pseudo-locales. Python
`test_android_language_catalog.py` compares registry tags with own application translations,
including region/script qualifiers while excluding UI/night/density qualifiers and libraries.
Kotlin test sources still require actual SDK/unit/device execution; Python inventory tests alone
do not prove native resource selection or recreation.
`LanguagePickerTests` checks Cancel/unchanged selection without writes, stale callbacks from an
older opening or owner, arbitrary option count and single admission of captured repeated selection.
`LanguagePickerGeometryTests` checks complete long-label text and current unclipped dialog bounds
at normal/doubled font scale, with Cancel still visible. Its configured native window and measured
label TextLayoutResult must agree on the requested fontScale. Initial/return focus readiness uses actual
window-focus signals. The selected option and returning opener explicitly allow focus in touch mode.
Retirement tests capture the same application closure supplied to the control through
`applicationClickKey`; Foundation's retained `OnClick` wrapper requires an attached Modifier node
and cannot represent delivery after disposal. Ordinary interaction tests still click the real control.
`AppearanceTests` enters the dialog and preserves its existing native
language/theme persistence and Activity recreation assertions. Actual CI execution remains required.

`ChatListPreviewTests` drives actual conversation rows for all six typed bodies and forwarded states,
with disagreeing legacy text/time, cached shared-profile labels, original navigation and a full-history
sentinel. `ChatListPreviewGeometryTests` reads actual semantic text layouts and unclipped bounds at
normal/doubled font scale and asserts the preview's actual layout fontScale; its inline density
provider needs no separate Dialog window. Its narrow host derives from measured text and current width.
It requires wrapping, complete non-ellipsized content, timestamps below the preview and contained
horizontal bounds, without guessed offsets or sleeps. These sources require actual SDK/device CI;
static lint alone does not establish rendered acceptance.

The iOS `MediaCacheUITests` use the active identity's settings in EN/RU. They exercise a saved
budget across relaunch, cancellation and confirmed Clear, and collect the current settings and
confirmation geometry. `ChatOwnerTests` checks that Clear confirmation expires on identity switch,
including a switch away and back to the original slot. The iOS activity-audience journey checks
both choice rows in Privacy, waits for the updated selection and verifies it after relaunch.

The iOS AppLock PIN-entry helper fully reveals the target secure field, taps once and waits for both
keyboard presentation and keyboard focus on that field before synchronous `typeText`. The existing
exact populated-value readback remains mandatory; a focus timeout fails without typing. The helper
uses no fixed delay, repeated tap or quarantine, and does not change the typed-profile journey's
separate native-entry policy.

The iOS appearance launch flows select Dark in English and Russian, relaunch the same app,
check the saved accessible picker value and restore Follow system. A Debug-only launch fixture
also observes the effective SwiftUI color scheme after selecting Light or Dark and at PIN unlock
before the app renders private content.

The iOS `ChatListPreviewTests` also sizes the production SwiftUI row at normal and accessibility
Dynamic Type sizes. It compares short and multiline previews and checks that a narrower row grows
vertically at accessibility size when original time, unread count and mute status are present.

`ContactNameSnapshotTests` separately holds a replacement read pending and failing, completes a
retired noncancellable read late, and fails a same-owner refresh. Each transition observes its
completion signal; replacement snapshots must stay empty/current, while refresh may retain only
that owner's last successful local names.

`MediaCacheErrorTests` controls unknown-read retry without default writes, raw invalid input and
indeterminate-write readback with draft retention. `MediaCacheOwnerTests` checks cancellation without
a confirmed mutation, a cancelled dialog callback versus a newer opening, repeated captured Confirm
admission, and late noncancellable completion after identity replacement. Gates are released in
cleanup even if an assertion fails; transitions use actual completion/readiness signals.
The widget leaves parsing, cache policy and confirmation decisions to common core through UniFFI.
`NativeMediaCacheTests` separately exercises real JNI exact input, confirmation, preservation of
independent fields, reopened identity isolation and actual cache clearing without losing private
notes/favorites. Only actual instrumented execution establishes this native acceptance.

Shared cache input tests cover integral-byte decimal/exponent conversion, exact non-whole MiB
round trips, range/overflow refusal and destructive-change boundaries. Store-control tests require
confirmation before mutation, reevaluate actual state and preserve the other preference and
unrelated data. Native export tests check typed invalid input, confirmation, restart and identity
isolation; these cases require actual CI execution rather than binding/lint-only acceptance.

`SettingsHubTests` checks the native category root has no collection/removal actions, detail panes
hide shell bars, collection Back returns to its category, and system Back restores the root.
The Privacy case scrolls to the manual link, then scrolls the enabled Back button into view
before tapping it and waits for the category root.
Existing settings tests enter explicit categories and await native values/rows after navigation.
After Activity recreation, the helper enters Settings before returning a restored detail route to
its category root; tests do not assume that selecting the tab resets its remembered route.
`SettingsFrameOwnerTests` captures an old collection callback, replaces its identity and invokes
that callback to prove it cannot navigate the successor. The route-only owner survives the app-lock
settings overlay without retaining native handles or loaded values.
`SettingsIconTests` checks all six root/heading drawable IDs, decorative semantics and icon-before-text
bounds in dark theme at English/Russian and normal/doubled font scale, while retaining the 48dp Back
target. Missing, mismatched, announced or misplaced icons fail the native regression.

`PhotoDownloadOwnerTests` controls the real three-choice native-settings presentation. Unknown reads
leave every choice disabled and retry performs no write; repeated captured callbacks admit one
change, and late completion of an old native-like operation cannot replace the next identity's
selection. A write that commits and then fails disables choices until read-only retry reconciles
the actual value. The widget delegates network/stranger policy and persistence to the existing core API.

`ContactNoteOwnerTests` checks exact multiline/non-BMP draft retention after controlled save failure,
retry and clear, unknown-note read retry without editable/Save controls, and an old noncancellable
native-like completion after identity replacement. Signals order each transition with separate
failure deadlines; no arbitrary delays or coordinate estimates are used. Native privacy, blocked
contact access and persistence remain covered separately by `NativePrivateContactTests`.

Android `FavoriteActionOwnerTests` drives the real private-save control with controlled native-call
completions: two captured callbacks in one UI turn admit one write; successful readback determines
the label; replacing an owner cancels its prior presentation; failed initial reads offer only read
retry before any mutation. The existing JNI private-contact tests separately cover durable native
state, typed policy failures and absence of public-profile/like/chat changes.
`SavedProfilesTests` separately checks lazy local-list reads, navigation only after an explicit row
press, captured Open callbacks during removal and after the row disappears, and cancellation on
identity replacement. Only the ordinary profile route performs the later network fetch; expanding,
refreshing or removing a saved row uses local native operations.

The bootstrap protocol fixture `native_linked_receiver_joins_existing_chat_without_old_history`
opens a linked device through public `ChatSession` calls against a real external node. Its existing
pair chat contains pre-enrollment traffic; after completed membership maintenance and native mailbox
processing, the new device has no previous messages and receives only subsequent traffic. The
sender's maintenance uses an explicit clock; protocol completions order the phases without sleeps.
The companion `native_idle_refresh_removes_a_revoked_contact_without_new_mail` reopens the existing
sender through FFI, publishes a contact device removal, and checks the durable MLS members before
and after ordinary receive without new incoming traffic or explicit confirmation. These fixtures
cover native receiving/maintenance adapters, not Android UI. The separate common protocol fixture
`a_third_own_device_reuses_the_private_group_and_syncs_both_directions` publishes a third own device,
runs maintenance on both existing members at the same injected clock, and receives the Welcome before
the new device performs maintenance. It checks the original group ID, bidirectional private changes
and absence of chat rows; this common-core proof does not imply three-device JNI execution.

The shipped desktop sticker-controller paging check awaits its actual listing completion, then
checks the localized Pack ID label, contiguous eight-digit prefix and accessible Remove target.
The full removal confirmation retains the complete identifier. Successful import retains one
local-storage confirmation without repeating the static hint. A collection read failure hides
only the exact redacted placeholder; genuine errors retain text-only Details. The Saved packs
focus capture checks that the ring does not overlap the disclosure marker. Controller readiness
and focus come from completed callbacks and the current DOM, with no timing or positional
assumptions.

The iOS typed-profile journey seeks the virtual age field with bounded drags from current visible
labels. If a later save or publication row is visible, it scrolls back toward the field. Each drag
awaits a changed viewport or the field's appearance. Editable/hittable readiness and measured
containment above the current keyboard precede native text entry. The About editor must report
keyboard focus before typing. The age field is checked through native entry and exact value
readback. The journey also checks invalid height, persistence, preview and relaunch.
The interest removal journey reveals the editor from its measured frame after refocus.
Once the editor is visible, the test reveals the next earlier row before removing it.

Android background acceptance retains exact-message ownership, offline reopen, reboot and
APK-upgrade/job-restoration phases. `android-mail-idle.yml` also verifies natural periodic delivery
under Doze and App Standby on the production 15-minute job; forced worker dispatch remains a separate
adapter check and is not accepted as proof of idle or periodic execution.

`NetworkPermissionOwnerTests` queues foreground permission continuations around the actual
`NetworkDraftScreen` and two native identities. It replaces and disposes the original form before
completion, verifies unchanged selection/active settings, and completes a current request as a
positive control. Invalid-address results avoid network timing. This controls callback delivery;
real API 37 permission-controller dialogs remain separate device acceptance.

For SDK-jar compile probes, compile main/debug and `androidTest` as separate Kotlin modules.
Use the main jar as a friend path and include the actual device-test helpers in the test module.
Combining source sets can create false private/internal name conflicts. Existing Gradle output
can omit test helpers and their Kotlin metadata.

The modern permission lane also runs `LocalNetworkDialogTests` after restored-profile cleanup.

AndroidX Test `SdkSuppress(minSdkVersion = 37)` gates the test class; setup separately requires target
API 37. Setup and restoration retain checked synchronous preference commits, not unchecked KTX writes.
It revokes permission and clears decision flags before starting the instrumentation process, then
restores the grant even if the foreground test fails. The actual `MainActivity` network form first
requires a denied request to complete with a native invalid-address result. A second OS request stays
pending while an owned alternate identity is selected and the activity is recreated; lifecycle
callbacks acknowledge old destruction and new creation before permission is allowed. The replacement
screen must show that alternate Peer ID, and the retired continuation must leave both identities'
drafts and active settings untouched. The fixture then restores the original selection through a
fresh activity, and a new request after the grant must complete normally. Cleanup verifies the
original inventory and alternate Peer ID before removing only the created slot; unknown inventory
changes fail closed. This uses direct main-thread recreation because
`ActivityScenario.recreate()` first requires RESUMED, which a pending system dialog can prevent.
Each edit and check-button tap
scrolls its target into the current viewport; completion requires the result row for that attempt's
address as well as the invalid-address summary. The one-shot auto-prompt marker
is set before activity launch and restored afterward, so startup cannot race a system dialog. `PermissionDialog` observes
accessibility events and resource IDs scoped to the current system-owned window with fresh
transition deadlines. It verifies that window's package through public PackageManager metadata;
it matches the observed resource entry within that owner window rather than assuming the APK
package is also the resource namespace. Traversal is bounded, ambiguous controls fail, and failures
include the observed package/flags/resource IDs without copying dialog text. It uses no translated
labels or guessed geometry. The retained report is
`local-network-foreground.txt`. Compilation alone does not establish actual dialog execution.

Android committed identity persistence uncertainty is acknowledged separately from operation failure.
`IdentityDurabilityTests` checks EN/RU/pseudo normal/enlarged dialog text, live-region semantics and current
acknowledgement bounds, selected-route preservation and retired callbacks across equal replacement
results. `IdentityActionsTests` retains committed selection, clears the notice on a synced successor
and refuses a cancelled owner's unconfirmed completion. These tests use completion signals.
The Android prototype inventory includes `identity-durability-dialog`; its awaited post-capture
fixture checks acknowledgement-only navigation, polite notice semantics and the shared focus,
scroll and hit-test calibrations, preserving the static screenshot.

Android publication callbacks admit one attempt synchronously before coroutine dispatch. Closed,
busy and disposed owners cannot launch another attempt; native authorization remains unchanged.
`PublicationAdmissionTests` invokes captured callbacks in one UI turn and gates completion with
signals, including disposal while the attempt is suspended. Edit/save cancellation remains covered
by `PublicationBoundaryTests`.

Profile facts use bounded label/value tracks and wrap long labels; safety actions wrap within the
current panel. Contrast retries align the actual text start inside its scroller, then restore scroll
and focus. The scroll calibration checks readable and deliberately low-contrast text both shorter
and taller than its container, deriving the taller paragraph from current geometry.
Opaque ARIA-modal contrast isolation also works when every action is disabled and focus stays
outside. Its calibration retains readable and low-contrast controls and verifies that auditing
restores the original focus and background visibility.

The desktop report-path regression uses a fake executable callback that rejects explicit broken
and unknown-step arguments. It checks that the report contains every actual invocation and both
negative controls; it has no positional process-outcome queue or fixed case count. Runner tests
load both wrapper helper paths themselves, so isolated discovery does not depend on other test
modules having modified the import path first.

The common native sticker download regression gates a real libp2p MediaGet response. It changes
the same fixture's durable Block/Clear state only after observing the request, then releases the
response and checks refusal without cached pixels. An unchanged-state case checks exact decoded
pixels and actual cache retention. Each listener/request/completion transition has a fresh failure
deadline; the fixture never uses sleeps or a production fetch hook.

The Android shared-sticker permission journey reads the exact contact and pack, pending envelope,
and applied inbox receipt from its disposable databases. Its Debug-only UniFFI probes use the
same bundled SQLite as Core and open connections read-only. Android 12's system SQLite 3.32
cannot parse the Core schema's STRICT tables. Gradle enables the `android-ui-fixtures` feature
for both Debug libraries, so the Linux host exposes the probe metadata and Android implements
the same calls on-device. Gradle verifies the probes are present in Debug bindings and absent
from Release bindings.
The iOS counterpart reveals its ready and outcome text using current LazyVStack geometry before
asserting it, so an offscreen virtualized row is not mistaken for an absent fixture transition.
Reveal gestures use slow native travel to avoid inertia bouncing a short thread back to its prior
offset. The permission request uses the enabled Send button's stable visible coordinates rather
than an additional hittability query that can reject the visible custom-layout control. Before Send,
the composer's native keyboard Done action clears its focus state without interrupting delivery.
The paused pack response uses the same stable visible-button activation before awaiting the saved state.

Android profile-share navigation targets the success dialog action by
`profile-share-open-chat`, then awaits the chat route and loaded composer as separate transitions.
The two-peer journey retains bounded active tags/bounds and delivery details on failure.
`ProfileShareDialogTests` physically clicks that action with a same-label background button,
covering Accepted and Queued outcomes, exact destination, dialog close and no second send.

Swift `ProfileDraftStoreTests` exercise raw profile inputs through the real shared parsers:
optional and impossible birth parts, height bounds, numeric overflow, seeking normalization,
unknown gender refusal and clearing disabled malformed fields. These deterministic input cases
need native iOS CI; Swift formatting/lint alone does not prove binding execution. The invalid
birth test attempts to replace the saved draft through the Rust-backed store, and the migration
fixtures write legacy JSON directly. The bound-proof tests use the shipping saved-review step to
check slot refusal before opening storage.

`RevealGeometryTests` checks form-scroll planning against actual label rectangles, viewport edges,
keyboard-reduced space and partially covered or oversized rows. These pure geometry cases run in
native iOS CI. A real settings-screen calibration also requires its native Network button to
provide a noneditable drag anchor and reveals the initially virtual Create control.
`reveal` accepts native hit-test readiness before planning a scroll, including
partially visible rows. Fully visible controls await readiness instead of unnecessary dragging.
Containment treats adjacent floating-point values from separate native snapshots as the same
viewport edge. The first Search row and a clipped negative case exercise that boundary.
For each completed native drag it recalculates the viewport and noneditable accessibility-label
or native-button anchors, resets its failure deadline only after changed geometry, and
rejects repeated/no-progress states. A caller can provide an explicit `dragAnchor` when selectable
text would intercept the gesture: the DeviceLink receive journey drags from its waiting label
instead of the selectable invitation code. Switch helpers reveal the actual native control separately
from its row label, await its enabled and hittable state, tap once, and observe the required value.
For a nested switch, readiness and the tap use the native control's frame relative to the window
from the same accessibility snapshot.
Freshly revealed switches, the app-lock recovery Back button and the sticker-file import button
also require the same nonempty frame in consecutive readiness evaluations before their single tap;
instantaneous hittability does not prove that scrolling or relayout has stopped. Publication never
blindly toggles an
already-confirmed value. All native iOS UI journeys stop at their first failed assertion;
subsequent interactions cannot turn failed setup into a long chain of unrelated failures.
Native execution remains CI-only; Swift lint does not establish simulator behaviour.

Linux, Windows and macOS injected desktop smoke suites require the opt-in Cargo feature `ui-smoke`.
`linux-test.sh` and native Windows CI enable it explicitly; ordinary builds and release packages
leave it off. The feature includes script embedding, test-only IPC, isolated config paths,
reduced proof-of-work settings, video fixtures and screenshot/failure injection. The production
`locale_options` query returns pseudo-localization and a feature-only Russian override together;
ordinary builds ignore test flags. Native macOS CI enables the same desktop feature.

The Desktop smoke step `readme-capture` renders two fictional results and a fictional chat through
the production renderer. Run it on a reopened identity in a disposable profile with
`DYAPP_UI_SHOTS` set. Select English or Russian with the normal smoke locale flags.
It saves `readme-search` and `readme-chat` in light appearance. See
[Regenerate the README illustrations](#regenerate-the-readme-illustrations).

Release packages are checked externally: `production-desktop-smoke.py` uses Linux AT-SPI,
and the shared `production-windows-smoke` action uses Windows UI Automation. A fresh profile
must expose a visible setup heading and an enabled Create identity button from the same locale.
Linux focuses the button and quits with Ctrl+Q; Windows closes the native window. Both require
clean process exit. Windows uses `tests/scripts/production-windows-smoke.ps1`: UIA window,
top-level window events wake startup; structure and relevant property events on the owned window
wake rendered-control readiness, and process exit also signals the wait. Avoid subscribing to
unrelated desktop subtrees. The original failure is flushed before provider diagnostics.
Native-window and rendered-setup transitions have separate monotonic failure deadlines; unrelated
events do not extend them. Readiness observers are detached before Close destroys the app's UIA
provider; shutdown uses the process completion signal and still requires a clean exit within its
own deadline. Flushed phase markers distinguish observer initialization, process launch, window
readiness, rendering, observer release, close, process completion and exit-code verification. If the child PowerShell host dies, the parent retains its
failure code and reports at most five matching recent Windows crash events with bounded messages;
absence of such events is diagnostic only, never success. A failure records the process/window and a bounded UIA tree, while
retaining localized visible/enabled controls, missing-label countercheck and clean Close/exit.
The artifact check rejects missing, empty or smoke-instrumented binaries.
Debian package sessions also run real WebKit counterexamples for missing/hidden headings,
disabled buttons and mixed locales; native functional flows remain in feature-enabled CI.
The clean package-test container provisions AT-SPI/WebKit introspection and xdotool.

The desktop Chats projection smoke measures the section gap from live element bounds in empty
and populated states, including after narrowing the empty explanation until it wraps. It compares
the request count badge with the Liked you badge and checks
the circle at zero, capsule at twelve, and horizontal centering of the text.

The desktop smoke runs in one async local scope. Its explicit `interface.js` imports the real
controller modules and exposes live `appBindings` and `appApi` views; shared smoke helpers live
in a local `smoke` object. No application or test APIs are published on the page global object.
Injected imports resolve URLs against `document.baseURI`, since injected scripts have no external
script URL. The shared DOM smoke calibrates required, optional and list lookups against valid controls,
missing elements and wrong element kinds. Functional scenarios use those same controller
objects and live state bindings (see
[desktop module boundaries](../architecture/ui-state-contract.md#desktop-module-boundaries)).

Shared desktop smoke scripts, including the test-only video frame renderer and smoke checks,
live in `clients/desktop/ui-tests/` and are concatenated in its `mod.rs` order.
Every native lane runs the explicit offline `safety-number` case after reopening its saved
profile, including lanes without a separate node binary. A local own-profile card fixture drives
real safety UI, native QR and clipboard commands; it does not establish online search or peer
authentication coverage. Geometry checks cover hidden status, visible status and QR preview.
Unknown non-empty smoke steps fail explicitly; the runner checks that rejection separately.
Linux, Windows and macOS CI retain `desktop-ui-results.json` with named case results
even when the suite fails. It records completed cases and an unexpected exit or
missing marker for the case that stopped the suite, plus a non-negative `duration_ms` for every
completed or handled-failure case. Sticker import, sticker reopen, peer sticker fetch and
chat flood checks emit fixed operation markers at start, completion or failure.
CI uploads the report alongside
the captured diagnostic output; a green job alone does not establish coverage of a named case.
Native keyboard checks request native focus when inactive, then wait for actual document focus
through the window focus event and a deadline;
restoring a desktop window also requests native focus. Notification click scenarios await native
hidden readiness before receiving mail and actual notification-click restoration afterwards.
A hidden GTK window can retain its active flag; notification suppression requires both visibility
and focus, so these scenarios do not await an unrelated active-flag reset.
Opaque modal accessibility audits temporarily
hide background paint outside the active dialog, preserving layout and restoring inline visibility
on success or failure. This avoids axe 4.14 counting occluded page blocks as text overlap.
Normal native scenarios await one shared calibration promise at startup, before opening dialogs
or changing scroll/focus state. Calibration and audits wait for bounded paint callbacks after
fixture/style changes. Standalone prototype calibration owns its top-layer dialog. Counterexamples
still reject real low contrast and foreground overlap; failures retain layout and axe check details.
Synthetic fixtures hide unrelated page paint while preserving layout and restore it on every exit.
Ready-screen checks release prior form-validation focus before the width reflow probe,
then reveal the heading through intersection/scroll readiness callbacks. They use its live
viewport bounds and hit test, retain genuine occlusion failures, and cancel observers,
listeners and the failure-only deadline on completion.
Chat list/message, identity peer/profile and public-name/contact-action scenarios live in paired
`*-smoke.js` helpers loaded before `chats.js`, `identity.js` and `names.js`, respectively.
Those entry scripts retain their existing exported check tables. Helpers share each scenario's
fixture object; independent phases run sequentially, with each pending-response race kept together.
`pendingSmokeCall()` creates a fresh promise on each invocation and exposes its latest resolver
synchronously, so tests can settle old responses after navigation without adding polling waits.

Notification settings smoke clicks each `name`, `fixed` and `text` radio choice, waits for the
save completion, then reads settings back before asserting persistence. Restart coverage
checks that disabling notices retains the selected choice; stale-profile read/write guards remain
covered by controlled completion callbacks.
Android `NoticeCardOwnerTests` controls read/write completion on the actual card with isolated native
identities. It checks single-save admission (including a captured old action), disabled pending
controls, failure recovery, retained content when turned off, and cancellation of presentation
continuations after identity replacement or disposal. Each transition awaits semantics or an explicit
completion signal with its own failure deadline. Native `IdentitySettingsTests` covers all four stored
modes and off/content retention across recreation; controlled adapters do not substitute for that JNI
persistence acceptance.

Desktop native smokes use `openArea('settings', category)` and `openSettings(category)`
to follow the actual category buttons, including parent collections, before operating
controls. The Python desktop smoke contract checks every literal sidebar destination against
shipped buttons and section IDs; missing runtime destinations report their names explicitly.
The helper rejects a hidden destination; it does not expose panes directly
or add waits for navigation. Settings navigation has its own Back/focus/reset smoke and checks the
Search, Chats, Profile, Settings visual and keyboard order at 720 and 360 px. Category navigation
also checks the quiet leading Back chevron, destination icon/ref and unchanged accessible heading
name for all seven root categories, parent focus/scroll restoration and negative controls for right
alignment (an actual 100 px offset), missing chevrons and mismatched icons. Nested headings deliberately have no invented icon
without an established clear mapping.

Removal smoke waits for the Cancel close event before reopening, with a fresh deadline for that
transition. Cache identity-change checks also await the final close event before collection paging;
collection focus assertions follow native document focus and synchronous paging handlers, with no
extra frame wait. Identity pagination
also exercises a detached removal button: rendering uses its stable reference, preserving the
control and its handlers for a later current-identity row. Collection smoke also checks explicit
table/row-group/row/cell roles after responsive layout activation. Controlled reload callbacks
exercise both success and rejection from an old identity while the current refresh is pending;
each start, completion and cleanup has its own failure deadline. Dialog readiness
requires both visible and open state, not only the hidden attribute.
The removal close handler ignores an old queued event after a newer opening becomes active.
Sticker removal waits for an explicit post-removal list-request signal before asserting loading,
then releases that held response before checking completion. The admission step has its own
named failure deadline through `timedChecks`; it does not assume a microtask count.
Publication checks inspect the dialog after the expected result and await its close event if
still pending. That fresh close deadline starts after proof/publication, replacing a fixed delay.
Disconnected-search checks require Open Network without Retry, then exercise generic, offline
and partial failures through completed production `runSearch` calls to catch stale recovery actions.
Desktop foundation smoke renders all six core chat-preview kinds with and without the
forwarded label. It supplies deliberately different legacy message text/time and requires the
core payload and timestamp, unchanged history data, no visual ellipsis and the original opening
callback. These cases are embedded in the native smoke inventory.
New-device acknowledgement smoke holds old and current callbacks across identity, peer and same-peer
reopening, for both success and refusal. It checks duplicate admission and that an old completion
cannot enable the current pending button, hide its notice or move focus; the current completion
still settles its own view. These six cases await actual callbacks rather than guessed delays.
Clear confirmation checks require both localized consequence paragraphs in order after the target,
while retaining Cancel's initial focus, return to opener and cleanup checks.
Android prototype geometry probes use WebKit text-only zoom for fixed-pixel typography and verify
that actual glyph lines enlarge while the viewport stays fixed; changing the root font size alone
is insufficient. Check text against its own layout block as well as the viewport and clipping
ancestors: a visible word can still escape its dialog surface.
Prototype first-message and received-request variants also audit the complete short Peer ID
and notice action labels at narrow widths and enlarged text. Their header reflow must preserve
ordinary chat, list, menu and dialog neighbors. The production/prototype state matrix covers
none, requestReceived, requestSent, open and closed: media are visible and enabled only for
open, while a received request retains its text reply and exact Block target. Focused hidden
media yields to a writable input without moving the Send slot. The none state has only the
first-message instruction; restoring its duplicate line or visible disabled media must fail
the negative controls.
Native desktop message-projection tests cover IDN/userinfo hosts, edits and deletion; the UI
link-host smoke consumes that IPC shape and retains the caption/no-preview assertions. JavaScript
must not reconstruct destinations from message text.
The Desktop photo-editor regression requires a 32×32 Remove control inside each thumbnail's
upper-right corner, rejects the old below-image position and checks separation from reorder
controls while preserving confirmation and focus. Peer-photo checks require no thumbnail row for
a single image, and distinguish accessible names
for decoded thumbnails from letter fallbacks. The search projection regression also requires all
full-image shard hashes, not just the first one. The real-node `photo-seen` fixture uses a
deterministic red multi-shard original to verify both the card thumbnail and full gallery image.
The shared native-frame sampler additionally checks Search cards, open and received-request Chat rows,
Liked you cards, the found-profile main/gallery images and verification-card rebuilds before and after
their owning area or list is hidden and restored. It uses current canvas bounds and rejects a missing
red native pixel even when the backing-store canvas still exists. Chat photo bubbles, link-review
photo choices and sticker picker frames receive the same after-reopen native checks. Safety QR checks
sample both the white quiet zone and black finder pattern after collapsing and restoring the panel.
Camera QR scanning uses offscreen computation and has no visible canvas to capture; blocked/passed
Settings rows have fallback letters only and no photo loader, so those rows have mechanism-level
exclusions rather than fabricated photo screenshots.
The Desktop overview-status race releases a paused mailbox result only after opening the
conversation. Late empty/count/failure/notConnected responses cannot replace `chats.ready` or expose
Network recovery over the detail. Back restores the current overview status and appropriate Network
action, and reopening repeats the guard without a timer. The Desktop conversation layout matrix checks empty none, failed first send, one message and a
60-message history at 1280x800, 440x800 and 440x600 in light/dark and 100/200% text. The area is a
column flex container, the thread grows to fill remaining space, the composer ends at the detail
bottom, and latest content stays reachable without horizontal overflow. requestSent and closed
retain their textual disabled explanations. Removing the flex rule must fail the empty-layout
negative control; captures cover empty and long history. The 102-text plus portrait-JPEG viewport
regression checks 1280x800, 440x800 and 440x600: initial latest/composer/global statusbar bounds,
middle-message index/offset after background refresh and resize, and bottom only after an own
message at bottom. Back removes chat-open state. Removing the bound and thread overflow must
reproduce the off-screen composer/statusbar; other areas retain ordinary document scrolling.
The request-row matrix covers short/64-character public names at 1280/440 and 100/200% text.
It requires primary name, compact shield-question/short-ID and nonnumeric status, with only
presence/mute secondary metadata and a separate preview. The marker has the full localized
`aria-label` and trusted-channel pointer/focus explanation without long visible copy. Whole-unit
status placement and no horizontal overflow remain required; open rows drop status. The legacy
single bold string plus inline badge and long verification text are failing negative controls.
Prototype captures retain the same hierarchy in Russian and forced colors. The shared numeric-badge oracle covers row unread 1/2/9/10/12/100 and section 0/1/12,
inline-flex circle/capsule geometry, text centering and no clipping. Unread retains accent plus its
localized accessible label, section totals are neutral, zero unread is absent and the existing
read/read-reply checks retain the correct removal. The negative control restores an inline row
badge while the heading oracle stays green. The conversation More regression checks
its accessible disclosure, none=Block-only and open five-item inventories, Arrow/Home/End/Escape,
outside click, Back and area dismissal. Clear and Forget packs enter through the visible menu;
Clear Cancel restores More focus. Missing More naming and the former detached action row are
negative controls, while the existing action handlers retain their peer/generation guard tests.
The Desktop composer surface matrix checks light/dark and 100/200% text at native 440/1280 captures.
Computed styles require a transparent thread over the body `--bg`, plus composer `--surface`,
`--text`, `--line` and full opacity in editable, sending and failed states. Refused text wraps with
the danger token and `role=alert`; requestSent/closed restore ordinary status, disabled controls and
textual cues. The matrix covers every appearance combination and rejects stale errors after a peer
or history-state change. The Desktop chat-header regression checks open, none and requestSent states, no-photo letters and a
red native frame after Chats hide/show. A held first-peer read resolves only after the second peer
opens, proving that detached candidates cannot paint a replacement header. The existing peer-photo
cache supplies every read; `chatHeaderPhotoShown` is the completion signal.
Android `SearchTests.publishedPhotoAppearsOnResultCardAndEmptyProfileKeepsFallback` and iOS
`SearchUITests.testPublishedPhotoAppearsOnResultCardAndEmptyProfileKeepsFallback` use real-node
publication to require the decoded result-card avatar and the empty-profile fallback, then leave and
reopen the section and open PeerGallery before returning to the results. Android also verifies the
ShellTopBar own avatar after Chats → Profile. The iOS fixture retains both peer sessions and uses the
photo peer's Like as the readiness signal for both publications.
`ChatsUITests.testPublishedPhotoAppearsOnChatRowAndHeaderAndEmptyProfileKeepsFallback`
uses the same peers and an empty-peer greeting to check the request/chat rows and opened headers,
including section restoration; the Android chat-contact journey performs the equivalent row/header
round trip. `PeerPhotosReadinessTests` separately rejects a previous identity's late image read.
Contact-renaming failure checks retain the exact
rejected editable text alongside its localized error. Chat-photo send checks retain an existing
text draft after successful sending and each tested refusal, including unsupported files.
Chat-photo rendering tests observe DOM completion for manual originals. A fixture-scoped wrapper
awaits the actual automatic-policy Promise, preserving its arguments and return value and restoring
the controller in `finally`. Opening and policy completion have separate named failure deadlines;
policy refusal requires no polling interval or extra task delay.

The mixed-profile node fixture writes its LF-only network configuration as bytes on every OS;
its regression intercepts the next native launch while simulating Windows text translation.

Photo controls use labelled vector icons. Avatar tests require fallback letters to stay out of
paint while a canvas is present and reappear after removal or decode failure; own and peer
avatars share that rendering contract.

Native identifier reflow checks count overlapping vertical bands of nonempty text rectangles,
not DOM fragment rectangles: chunk spans and WBRs can produce many rectangles on one line.
The check waits for fonts, retains narrow/wide wrapping assertions and rejects horizontal clipping.
The shared `installIdentifiers(strings, targetCode)` can observe a single code element; the default
invocation still observes the document body. Native smoke checks initial and replacement formatting
with detached siblings, so the body's default observer cannot mask a scope error or change the
outside sibling. Each replacement awaits its actual mutation signal with a fresh failure deadline.
The smoke also replaces a short one-chunk ID with the same text: formatting must restore the chunk
even when the replacement has the same raw value and child count. Cache reuse requires the same
child nodes, since node counts alone cannot distinguish a formatted chunk from a new text node.
Settings return helpers scroll the actual Back control into view before clicking, then await each
parent route. `SettingsBackReadinessTests` starts collection pages at their end with content sized
from the current viewport and requires Back to begin above the viewport; the helper must restore
root through both route levels. Network draft persistence invokes the enabled Save control's real
semantic action, then waits for saved status before recreating the Activity; moving IME/pointer
geometry is covered separately from persistence.

Interest editor/search regressions compare the exact `EditableText` semantic value. A labelled
Material text field also merges its title and supporting hint into `Text`; treating that combined
list as the editable value rejects correct input. Keep separate label/hint geometry checks and
save/reopen/validation assertions.

`ChatMessageSelectionTests` checks different-author collisions, exact lookup in either row order,
regenerated binding records and refusal of old incomplete selectors. `ChatSelectionRestorationTests`
restores actual saveable form state within the same owner opening and requires both edit/delete keys
to select the same full native author/group/ID. The existing missing-edit dispatch regression retains
its empty-history case and also tests the legacy key against a colliding two-author history: no task,
sending/status change or draft loss is permitted. Activity replacement with a new owner remains a
separate lifecycle contract.

`NativeForwardUiTests` prepares two conversations through the actual registered application owner and
the suite's external node/TestPeer clients. The composer saves its bounded draft under the slot,
owner Peer ID and conversation Peer ID so it can restore the same chat after Activity recreation.
Activity recreation reloads durable rows without a guessed
mail-poll delay; the real shell then exercises received-text Forward, Cancel, exact full-ID selection,
confirmation and loaded destination navigation. The receiver must store the app identity as forwarder
with matching group/message IDs. The sender history and an isolated production `ChatContent` rendering
of the receiver's unmodified JNI history must show Forwarded. The latter is renderer coverage, not a
second registered Activity or OS-background proof. Native/Compose transitions retain existing deadlines;
selection/confirm use installed semantic actions to avoid IME pointer races. This scenario requires actual
Android CI execution before its delivery acceptance is closed.

`ChatForwardUiTests` mounts the production forwarding boundary, host, menu and dialog over a
controlled native seam. It checks received text has Forward without own edit/delete actions, searches
for an off-page full target ID, retains the complete native source selector, admits queued submission
once and preserves draft/held/edit state. Reopening an actual identity object with equal IDs retires
an old installed confirm callback. Real JNI/network delivery and destination-history feedback are
separate acceptance, not inferred from the controlled navigation callback.
`ChatForwardGeometryTests` uses the same host fixture with matching localized resources and normal/
doubled font scale. It scrolls actual selected/full-ID rows into view, checks complete measured text,
and compares action-label bounds to their current buttons. No guessed pointer offsets or color checks.

`ChatForwardReadCancellationTests` cancels one signalled native-style read, starts a replacement
before releasing the old result and joins each actual outer read job. Both old success and old failure
must leave the replacement busy, empty and error-free until its own completion; no submit is admitted.
`ChatForwardCancelDialogTests` mounts the actual dialog/actions/state with an observable outer loader
job: Cancel must close while the controlled read is still unfinished, and its retained application
callback cannot close a fresh dialog. Release joins that original loader before checking the new state.
This fixture isolates dialog cancellation; full shell/host and JNI forwarding remain separate acceptance.

`ChatForwardPresentationTests` cover exact offered selection, read/pre-commit errors, explicit retry,
terminal Accepted/Queued results and retired callback admission. `ChatForwardCompletionTests` holds
the synchronous backend behind an entered/completion signal, creates the replacement before release,
then joins the actual outer send job. Late success and caller cancellation cannot publish a committed
result or failure into that replacement. These controlled callbacks do not prove JNI delivery or picker UI.

Common forwarding target tests use real SQLite state to cover request/open/closed targets, exact
source selectors with no available destination, blocked/own/unknown sources and local Clear. An
unreadable conversation table must fail instead of becoming an empty picker. Native forwarding tests
compare sealed-device/outbox snapshots around the read and recheck a held choice after blocking;
these fixtures are local-store admission coverage, not network delivery or Android picker proof.

`ChatConfirmOwnershipTests` invokes the actual installed Block/Delete confirm and cancel callbacks:
cancel/reopen, a replacement message, an equal selection under a new form, and busy admission before
recomposition all refuse stale authority. The current callback still acts once and observes the selected
message before dismissal. Existing native operation/failure tests remain required; these UI callback
tests do not substitute for core authorization.

`ChatClearOpeningTests` exercise unknown/busy admission, exact-target replacement on retry,
cancel/reopen retirement, disposal and a different active dialog without elapsed-time assertions.
`ChatMenuTests` waits for the actual verified/enabled Clear control before confirming; its injected
reader supplies presentation data only, while native target/mutation tests cover real admission.
`ChatClearDialogTests` reads the actual clipboard, retries a controlled failed target read and invokes
retained application callbacks after the reader opening is replaced. `ChatClearGeometryTests` checks
EN/RU at normal and doubled font scale: current bounds preserve name/ID/copy/consequence order,
scrolling reveals every complete text layout, and both actions remain reachable. These checks require
execution in Android CI before runtime acceptance. The real-node `NativePhotoExchangeTests` also
checks the generated Clear target's owner/peer, own-ID refusal and unchanged complete photo selectors
before its existing cached-original Clear check; the conversation remains open after local cleanup.

`ChatMediaVisibilityTests` uses the actual `MediaChatContent` and controlled native picker adapters.
At English/Russian and normal/doubled font scale it requires enabled Attach/Stickers only in Open,
and no media nodes in None, RequestReceived, RequestSent or Closed. Moving a focused picker to
Closed must clear focus; these assertions fail on the former always-present disabled controls.

Android Clear target checks preserve name, labelled full raw-copy ID and consequence order, including
wrong/missing target, markup, label, order and chunk counterexamples. Tall-dialog checks require
supported safe centering and reachable text/control bounds at real enlarged text sizes.
Android captures also reject modal scrims that fail to cover the viewport or place their dialog
outside its reachable start; the matrix includes the rename dialog. Enlarged-text modal checks
scroll actual controls into view, hit-test their current centres and require the background scroll
position to stay unchanged.

The native desktop shared UI regression selects long paths in the key backup and removal markup.
It waits for identifier formatting and layout, checks one text fragment per wrapped line, and
compares the selection's text to the source file path. The profile photo smoke measures the gaps
below Add photo and the public-name field from their live bounds against `--space-1`. Removing
the photo hint class must fail that check. The action row also keeps at least the resolved
`--space-3` gap before the Peer ID card within 0.5 px; a zero-gap negative control rejects the old
touching layout. Remove is a 28 × 28 px circular control centred on the
upper-right thumbnail corner within 1 px, with a contrasting fill/cross and halo. A negative control
restoring the old 32 × 36 px inset must fail. English/Russian and light/dark captures retain the
focus ring and separate it from both reorder controls at 1280/800/640 widths.

The Desktop interest and excluded-company smokes measure actual 440/1280 px bounds for 0/2/4/32
interests and a 64-character label. They require 8 px tag/action gaps, 4 px Add-to-hint and 12 px
hint-to-Birth gaps, disjoint tags, 24 × 24 close targets and unclipped focus. Native Enter/Space
activation on Linux/Windows checks first/middle/last removal and next/previous/input focus; the
shared native-button semantics also run through click activation on macOS. Zero-gap and unnamed-cross
negative controls must fail. The prototype carries the same five production IDs and populated tags
for its frozen layout matrix; focused counterexamples require every ID, and injected zero-gap or
sub-24px mutations must fail during capture.

The Desktop identity avatar smoke renders two different synthetic JPEGs and a no-photo identity in
both the Settings ID rows and switcher buttons. It switches `first → second → first`, checks the actual
canvas channel or visible letter fallback after `ownAvatarsShown` and `identityAvatarsShown`, and rejects
peer or network commands. At 440/1280 the shared `nativeFramePixels` helper samples both photo rows in
the actual picker and Settings frames before hiding and after restoring their containers, using current
bounds and device scale; the no-photo row retains its fallback. The same helper backs the own-profile
red/blue native-frame oracle. Link completion and the own-identity removal dialog also exercise their
production flows and native photo frames after reopening. Fresh reads, cached paints and active-identity
paints all join the identity readiness set. A cached no-photo row initializes its fallback before DOM insertion; the connected
guard applies only to a real photo decode. The shared cache tests cover sealing, wrong keys, torn input
and invalidation.

Prototype screenshots serve the mounted assets through an ephemeral loopback HTTP origin,
including the shared identifier ES module. No external network access is needed.
The classic screen setup publishes a readiness promise for each profile search recovery scene.
The native load observer requires that promise and waits for its render before measuring layout.
A visible native or ARIA modal is captured in the current viewport: WebKit's full-document
snapshot can reflow its scrollable content and change its scroll position. Pages without a
visible modal retain full-document captures. Snapshot selection completes through the JavaScript
callback before a fresh snapshot failure deadline starts.
Use the manual `prototype-review` workflow or run `make ui-prototype` locally after changing the
prototype or its helpers; JSON measurements go to `build/ux-research/prototype/`.
D1-D3 are checked at each screenshot, including
negative fixtures for long titles, wrong Cancel keys and duplicate/missing defaults.
Selection dialogs may have no default; other dialogs must declare exactly one.
Forget shared packs declares Cancel, matching the native dialog's initial focus. Before revealing
the readiness message, the iOS test dismisses any keyboard left by the preceding reply. After sending
the sticker request, it dismisses a visible keyboard again before revealing the delivered receipt.
At 440px in English and Russian, the profile view checks the contact safety button's full
keyboard focus outline. The shared profile action row leaves space above its controls for the outline.
The profile choice dialog has its own screenshot state. Keyboard checks register the native
close listener before Escape and await close plus restored focus. Each JavaScript/snapshot
transition refreshes the failure deadline and parent watchdog only after prior completion.
Native-dialog calibration temporarily closes an existing modal before injecting fixtures and
restores it afterward. WebKit's BODY and native dialog-root boundary stops are bounded separately;
a native root is permitted once only between the last and first controls, in either direction.
Callback tests drive deadlines directly and reject missing close, late completion and focus traps.
They wait for `document.fonts.ready` and two animation frames, with a
30-second failure deadline, before measuring layout. The desktop composer check changes
text through input events and compares the field's current bounds and focus as Send
appears/disappears; it does not assume a window coordinate or add a layout sleep.

The Android read-receipt persistence test waits for the native-loaded enabled switch, invokes
its semantic toggle action, then observes the completed state before reading native storage.
Each transition uses the shared readiness deadline; recreation verifies persisted On before
restoring Off. This persistence check does not depend on a tap coordinate during layout changes.

Android profile-sharing coverage extends the existing two-peer request/reply test:
the peer sends a profile link, the app opens it, shares through the destination
picker, and checks delivery in the peer's history before testing card/back
navigation. On returning to the chat it waits for the enabled composer, which observes a loaded
history snapshot, then reveals the card through lazy-list semantics and taps its current bounds.
The thread shell alone does not establish readiness. Failure context includes bounded thread,
status and delivered-message text. Separate production-bubble tests reveal and tap incoming
and own cards after newer messages, including the own-message menu wrapper.
It also opens a link to an unpublished peer and checks the unavailable
state, retry and return to the thread. Separate dialog tests exercise empty,
failed, queued and busy states.
These checks require Android instrumentation; lint alone does not execute them.

Android `SearchOutboxJobServiceTests` exercise framework start/stop through a debug-only service
that inherits the production lifecycle and calls the real native outbox. They run on the existing
API 31 emulator: a free job ID excludes both production IDs, and the fixture owns an isolated
native registry and credential. Native admission, key-open completion, platform stop and full worker
completion each have readiness callbacks with a fresh failure deadline. The final callback follows
the completion decision, so native return alone cannot falsely prove suppression of a late
`jobFinished` request. The debug component and configurable probe are absent from release builds.
A malformed fixture database also exercises native failure and the actual retry request without
replacing its bytes. Completion flags are captured together for one execution, so legitimate OS
retries cannot invalidate assertions through growing counters. These checks do not prove elapsed
OS backoff, reboot persistence, network recovery or deadline scheduling; those runtime cases remain
planned. Host SDK compilation does not execute them.

`LocalNetworkPermissionPhaseTests` uses an isolated native identity and real Rust connection checks.
Both API 31 lanes execute the `legacy` phase before their suites to prove that the guest can
reach the loopback node. If the guest starts without a route, the runner cycles Wi-Fi once before
the probe in either lane. Native connection completion admits the suite. A failed phase stops
immediately with the guest-to-node
address, last native connection result and guest route lookup, without bulk-suite retries or emulator
restart guesses. Successful-connection readiness gives each native operation the transition's remaining
failure budget; it does not repeatedly discard an unfinished handshake after an arbitrary five seconds.
The separate expected-refusal probe keeps its bounded negative-result budget. The helper
`android-lan-permission-phases.sh modern` brackets separate instrumentation processes with shell
permission grant/revoke, checking granted, denied, regranted and revoked states against an owned LAN
node. The first granted phase activates one retained native identity in an isolated
`noBackupFilesDir` registry. Later phases verify its slot/Peer ID and reopen its exact saved active
settings, without reactivating or replacing them. An atomic public checkpoint requires the preceding
phase, both fixture addresses, the same authenticated node Peer ID and a different
boot/PID/process-start marker. A secondary internal Docker bridge uses documentation-only
`198.51.100.0/24`; the existing node binds loopback plus `198.51.100.2`. Every modern phase must
reach the same pinned node through that destination, even when the LAN connection is refused.
It exercises the platform's non-LAN permission path, without an external Internet service or a
claim of global Internet reachability. Neither probe activates new settings. Each successful
phase exports a bounded `local-network-<phase>-receipt.json` with addresses, owner, node, process
and SDK/target; missing or mismatched receipts fail even after passing JUnit.
`android_lan_receipt.py RECEIPT PHASE LAN_NODE NON_LAN_NODE` validates the exported record.
The final granted
cleanup removes only that fixture and restores its prior inventory through the native registry.
Revocation must happen outside instrumentation because the OS can terminate the app process.
Successful connections use native readiness; refusal is checked from the completed native result,
not elapsed time. Each invocation has its own failure deadline and retained report; a failed JUnit
report stops the sequence even when adb exits zero. Without a requested phase the class is skipped.
`ui-test.sh android-permissions` provisions an API 37 Google APIs 16 KiB x86_64 image and runs
these modern phases. It reuses the built APKs read-only, with separate AVD, node and report data;
the extra system image belongs to `android-permission-tools`, outside the release toolchain.
Current paired-route device execution and foreground OS-dialog/callback ownership coverage
remain acceptance gates. API 31 and fake-ADB tests do not prove API 37 socket enforcement.

> **Status:** derived from `tests/scripts/ui-test.sh`, `tests/docker/compose.ui.yml`, `tests/docker/Dockerfile.android-test`,
> `tests/docker/Dockerfile.linux-test`, `tests/scripts/*-test-*`, `clients/ios/project.yml` and `clients/macos/Cargo.toml` and the test sources on
> 2026-10-06. Nothing here was run for this document; test counts are counted from source, not
> from logs. For the target contract see [empty-app-contract.md](../platforms/empty-app-contract.md);
> for the CI jobs see [ci-matrix.md](../development/ci-matrix.md).

Docker UI stages capture Gradle/emulator output in memory and print one `OK` line, or the
captured output and an `ERROR` line. `DYAPP_VERBOSE=1 make ui-test` streams live output. See
[Docker check output](docker.md#using-the-helper-script) for capture limits.

The Linux loopback pair also sends a public profile link through the Share dialog, reopens the
recipient, opens its real profile card through verified native fetch and follows Message back to
the writable chat. The fixture shares the sender's own public profile to avoid a third published
identity; production Share filtering and private-state/stale-fetch guards retain their separate
native and controller tests. Execution of this added node scenario is CI-only.

The native photo-protocol retry fixture keeps its established invitation records scheduled as
accepted setup, so the photo is the only due operation. It finds the expected envelope's persisted
due boundary through the public Store API, checks immediately before/at that boundary and retries
once. No wall-clock offset window, global contact resume or arbitrary attempt count synchronizes
this regression; the real responder records the envelope before completing its reply.

## Android Compose test setup and callback ownership

When changing Kotlin member APIs, search both qualified calls and unqualified calls inside
extension functions. `ChatFeedActions.shareProfile` uses `history(peer)` and `send(peer, text)`
without a receiver. `make lint-android` does not resolve method signatures; native Android CI
must compile the changed callers and generated bindings. Fixture helpers that call `setContent`
take `ComposeContentTestRule`; base `ComposeTestRule` supports synchronization/input only.
Call `setContent` once per test. Multiple native UI phases reuse a mutable root scene with fresh
reference-owned routes and await disposal/completion instead of installing another Compose root.
`Opened.Ready` and `Opened.Recovery` deliberately keep reference equality: reopening the same
slot/peer is a new UI owner. Preserve these class identities and key asynchronous routes by the
opening, not only its coordinates; stale callbacks must not act on an equal-coordinate replacement.

Raw `onNode`/`onAllNodes` are receiver members: call `compose.onNode(...)`/
`compose.onAllNodes(...)` without importing top-level functions. Likewise `assertExists` and
`assertDoesNotExist` are `SemanticsNodeInteraction` members; retain their node calls without
`androidx.compose.ui.test` imports. Main-source CodeQL compilation does not validate androidTest
imports; the Android test-APK compiler remains the authoritative check. Named helpers such as
`onNodeWithTag` remain extensions requiring imports. Create Compose rules through
`androidx.compose.ui.test.junit4.v2.createComposeRule` (or its Android rule counterpart): the old
factory is deprecated and `-Werror` rejects it. V2 queues coroutine effects with StandardTestDispatcher;
await actual state/UI readiness rather than depending on immediate effect execution. For UI-owned
session transitions, use `compose.awaitSnapshot` so queued effects can resume; `runBlocking` with
`Flow.first` can starve them. Pure IO retirement after disposal still awaits its real worker.
App-lock configuration callbacks capture initial-only versus OS-authorized replacement from their
specific settings route, never from mutable Activity state at invocation. Key the settings form by
that authority mode so changing modes cancels its prior coroutine scope. Core initial-only admission
checks New/Off and writes under one guard; a Kotlin mode preflight cannot replace that boundary.

Localized instrumentation content uses `LocalizedTestContext` so context/configuration/resources
agree and the actual Activity picker registry survives the configuration-context substitution.
Use its font-scale argument for geometry cases; retain the original locale and text-layout assertions.
The helper gives a real parent ComposeView a configured Activity-based context: a platform Dialog
creates a separate owner and resets LocalDensity from its View context. A composition-local override
alone does not scale that window. Keep the View/composition stable across configuration changes so
remembered edits survive; retain the Activity window token and picker registry. Base the window
context on the actual parent View's Activity context, not an application configuration context.
Visual evidence must measure TextLayoutResult density inside the actual window, not label frames
from requested settings.
Create fixture locales with `Locale.forLanguageTag(language)`: the current SDK deprecates the
single-string constructor and Android test compilation treats that warning as an error.

When a native status/page object is a callback-admission token, use Compose
`referentialEqualityPolicy` (or a separate explicit token). Default structural policy discards
an equal fresh object, retaining the old reference and making stale callbacks appear current.
Use actual `Opened.Ready` objects for operation-owning chat feeds; slot-ID equality alone does
not identify an opening. File-picker registration belongs to component initialization, and its
read/import job must outlive clearing the picker ticket while staying within the manager opening.

Compose `produceState` restart keys do not recreate its remembered initial state. Profile loading
uses an outer keyed composition for peer/feed ownership and verifies coroutine activity before
publishing a fetch result; preserve both guards when changing retries or data sources.
App-lock startup keys its read and initialization state by the Activity owner, but keeps admitted
application content outside that key: an Activity-instance key around content changes nested
`rememberSaveable` identities on recreation and loses restored navigation/wizard state.
A `StateFlow`/Compose consumer can conflate a worker's busy and idle frames. UI admission latches
therefore use an explicit worker completion result, independent of the UI coroutine; observing
`busy = true` is not a prerequisite for releasing a completed validation-error retry. Generated
UniFFI records can compare structurally equal across fresh reads: comparison form ownership uses a
plain reference token, not the record itself.
For a dynamic owner-key array, use one structural key such as `key(owners.toList())`.
The Kotlin/Compose compiler 2.4.21 crashes in `irJoinKeyChain` on a spread-only `key(*owners)`.

## Android local-network permission tests

Android targets API 37 and declares `ACCESS_LOCAL_NETWORK`, including for raw Rust TCP/UDP.
The activity asks automatically once after unlock, with a persisted marker; a user network-check
can request again. Both OS and target must be 37+ before requesting. Denial still releases
foreground checks so public-network traffic remains usable; background jobs never show a prompt.
Disposing a network form drops its pending permission continuation rather than redirecting it to
another identity. Permission state is rechecked for every request; no IP/DNS policy is copied
into Kotlin. Pure callback tests do not prove API 37 socket enforcement: device coverage remains
required. SDK-jar probes must compile main/debug and androidTest as separate Kotlin modules with
the main jar as a friend path: merging source sets can falsely conflict on private/internal constants.
Instrumentation test SDK gates use AndroidX Test `SdkSuppress`, which the runner and SDK lint both
understand; `RequiresApi` only propagates a caller requirement. When fixture setup needs a commit
acknowledgement, retain the Boolean check in a dedicated editor helper: KTX `edit` returns `Unit`.
The foreground permission test invokes the enabled network action through Compose semantics after
editing the seed. It then observes and answers the real Android permission dialog. This keeps the
permission test independent of the keyboard's focus, insets and scroll geometry.
Compile the actual device-test helper sources in that test module too; an existing Gradle output
directory can lack their classes/metadata and produce false unresolved or private-constant errors.
See [Android guidance](https://developer.android.com/privacy-and-security/local-network-permission).

## Android text and network-policy fixtures

The lifecycle text fixture drives the sender's pending outbox when immediate node delivery fails.
It waits for the original peer and message ID in native history without staging a second message.

Compose text calibration fixtures put size-constrained Text inside a Box with loose child minimum
constraints. A Text directly at the test root can inherit exact window minima that override its
requested width/height and prevent every intended wrapping/clipping case. Derive dimensions from
the current natural text measurement and retain explicit calibration preconditions with compact
layout diagnostics; an SDK compilation does not prove those runtime conditions. For no-wrap
horizontal calibration, capture the actual onTextLayout callback: CI observed that the semantics
adapter reconstructed two wrapped lines for softWrap=false. Keep the horizontal-clipping assertion
and assert no vertical overflow so another rejection cannot mask a broken horizontal guard.

Use public API 31 `NetworkCapabilities.capabilities` snapshots in network-policy tests.
`addCapability` and `removeCapability` are hidden SDK APIs. Keep these tests independent of
the emulator's live connection and callback timing.

## Android retained-peer and worker-peer fixtures

Android instrumentation runs retained-peer and worker-peer prepare/reopen/cleanup phases in separate
invocations before the forged-search fixture. Both use native inventory and credential ownership.
Worker-peer uses the actual `noBackupFilesDir` registry, atomically records only public selectors and
the previous logical selection/inventory, then removes only its fixture and restores that selection.
Recovery, unfinished checkpoints or fixture selectors naming pre-existing inventory fail explicitly.
A normal suite skips phase-only tests without their arguments. Worker phases publish a retained pair,
record an anchor ID, stop the real node, queue and reopen the exact offline ID, reboot the guest,
verify that ID again, then restart the node
and check incoming/outgoing IDs through a JobScheduler-dispatched `MailJob`. Only the counterpart advances
its mailbox directly. The message checkpoint is bound to both native Peer IDs and the initialized current public device
keys read through the offline core directory; reopen compares both keys and never republishes profiles. Only preparation lowers test PoW; receive phases use a fresh process with production defaults
and reject the preparation process by boot count, PID and process start timestamp. Native explicit-seed
mail uses the client swarm without the node dial guard, and direct profile verification checks content
and signatures rather than search PoW. This does not establish default-policy search/discovery coverage.
`catchUpScheduled` uses a separate expedited one-shot job targeting the real service, dynamically
allocates an unused job ID and cancels only that test job. It refuses live Activities as alternate mail
consumers. FileObserver changes wake read-only history checks with the remaining transition budget;
SQLite SHM writes do not reset or satisfy readiness. This checks service dispatch, not the production
periodic job's timing or idle policy. The host reboot helper requires a changed kernel boot ID, boot
completion and package-manager readiness with fresh deadlines, and probes production job 1 before any
instrumentation launch can reschedule it. Its JSON report records the before/after boot IDs and job
states. Before worker catch-up and on activation failure, the lifecycle artifact records the guest
route to the emulator gateway and a separate host-loopback TCP probe. Compare both receipts with
the instrumentation output and node listener log. The probes do not alter the catch-up verdict
or its deadline. The worker fixture registers the shared mail stage sink before opening
the registry. It records local persistence, node acceptance, retry scheduling and
mailbox processing through cursor commit in the existing native reports.

Android's lifecycle lane runs the native `outbox_retry` test against a loopback `dyappd`. The
fixture adds and removes one synthetic recipient mailbox from the daemon's deny list. It observes
the daemon applying each change and answering Info. Instrumentation requires the FFI write to be
queued with a logical ID after refusal, observes the sender reschedule it, then receives the same
ID exactly once after the fixture removes the entry. Two refused writes can open the only node's
circuit before the sender's mailbox read. Only the sender's exact NotFound outcome can continue
while the test waits for the retry receipt or observes delivery after circuit recovery. The test
records the fixed mail stage codes in logcat. The fixture records only Info and deny reload outcomes.

The API 31 lifecycle lane also runs a guest-local NetworkMonitor
probe after its delivery and publication phases. It waits for the platform to retry
an HTTP 503, then serves a 204 and waits for a Wi-Fi capability callback matching
production job 1's network request. It records that job's connectivity constraint
before and after validation, restores the emulator's test URL settings, and never
forces the production job. This validates the fixture before the separate Doze and
App Standby delivery acceptance. The build suite preserves `app-base.apk` and `app-upgrade.apk` under `build/android/lifecycle/`
(outside Gradle's replaceable output directories). It assembles the upgrade with
`-Pdyapp.testUpgradeVersionCode` set to the base APK's `versionCode` plus one and
`-Pdyapp.prebuiltRust` in the same container/signing context. The runner verifies the
replacement APK's version before publishing the two APKs.
Only debug variant output versioning changes. Both emulator builds must pass
`-Pdyapp.debugAbis=x86_64`: skipping Rust compilation without retaining that selection can package
arm64 dependency libraries without an arm64 core. While the node remains offline, the UI runner installs
the upgrade with `adb install -r`, probes job 1 before launching instrumentation, then requires installed
`longVersionCode` to exceed
the value checkpointed during preparation, then reopens the original native pair and queued ID.
The same offline phases verify a previously fetched incoming JPEG through JNI and ImageDecoder,
using a pair-bound full selector, SHA-256 and dimensions; they reuse the host-owned node stop
rather than rewriting client network configuration. Runtime reboot/upgrade evidence and
Doze/App Standby remain separate acceptance.
Incoming PNG phases use the same actual native registry and public `WorkerMailRecord` proof;
`incomingPngPhase` selects prepare, cold offline reopen and fixture cleanup in separate invocations.
The host/node FIFO controllers acknowledge child exit before the offline read, and PNG lifecycle
acknowledgements use `png-node-*` report names so worker phases cannot overwrite their evidence.
Only preparation lowers fixture proof costs; reopening requires a new process and existing protected
credentials. Preserve the previous identity inventory and logical selection through cleanup.
Prepare and scheduled catch-up have a 15-minute outer process guard for multiple independent steps;
individual proof, connection and delivery waits retain their own completion-based deadlines.
The emulator test node is supervised through shared report FIFOs. One host client at a time runs
`timeout 30 bash tests/scripts/android-node-control.sh command /reports/node stop` (or `start`,
`status`, `shutdown`). Stop/shutdown acknowledge only after child exit; start acknowledges spawning,
so the next native connection check must separately establish listener readiness. A timed-out exchange
must fail the phase, not be retried against a possibly stale acknowledgement. Controller tests run with
Python unittest and use pipe readiness and Linux pidfds; they do not build Android.

## Host client for Android incoming PNG images

`cargo run --locked -p dyapp-client --example android_photo_fixture -- LOOPBACK_MULTIADDR ABSOLUTE_NEW_DATABASE PEER_ID`
starts an ephemeral host client against an existing test node. Only literal loopback TCP addresses
are accepted before lowering fixture proof costs. Owner/device/sealing secrets stay in memory;
the database is newly created and is not reusable after exit. The tool never runs a node.
After profile and key-package publication it prints a public `ready`/`peer` JSON line. Send one
newline-terminated JSON command at a time: `receive`, `text`, `photo`, or `quit` in `op`.
`receive` performs native outbox/inbox work and reports `open`/`more`; `text` sends a fixed fixture
message. `photo` accepts `bytes` (PNG byte array, at most 1 MiB), `width` and `height`, seals and
submits through the normal MLS attachment API, and returns only the committed ID, acceptance
flag and plaintext SHA-256. Zero claimed dimensions deliberately model unknown incoming geometry.
The signature check does not prove pixel validity: Android's normal incoming-image path must check
and decode the actual file. Commands are bounded; malformed input or native errors end the process.
Use `--listen` instead of the Peer ID to accept one guest on `127.0.0.1:33446` inside the
emulator container. Stdout reports `listening` after binding; the guest sends
`{"op":"init","peer":"<Android owner ID>"}` and receives `initialized`, then the native
publication's separate `ready` response with the host Peer ID. The guest reaches this listener
at `10.0.2.2:33446`; the separate UI container's loopback is not the guest's host.
Each TCP command has a fresh frame deadline; fragments never extend it. Reads run outside
the Tokio driver thread, and Quit acknowledges `closed`. Invalid initialization/input ends the process.
The example enables its guard tests in ordinary workspace test discovery.
The Android build exports the host example alongside the APKs and daemon. The emulator container
supervises it through the existing FIFO lifecycle controller. The UI runner invokes
`NativeIncomingPngPhaseTests` with `incomingPngPhase=prepare|reopenOffline|cleanup`, records the
binary SHA-256 and separate `instrumentation-incoming-png-<phase>.txt` files, and stops/waits for
the host. The general suite excludes these phases; no uncertain submission is retried.
Source-bearing runtime evidence remains pending. `IncomingPngChecks` runs the same assertions
against its caller-owned native session. The phase
pairs a normal Android client with the host, receives PNG images
with known and zero claimed geometry, checks exact original bytes and ImageDecoder pixels, then
damages the newly created sealed cache file and requires online recovery. A separate signed 41×20
claim for the actual 40×20 PNG must fail as corrupted without creating a cache entry. A second
negative case changes the parsed IHDR to 8001×8000 and recalculates CRC with Java's standard CRC32;
Android's bounds-only parser must observe that geometry. JNI must reject the oversized frame before
any allocating pixel decoder runs, even with zero claimed dimensions. No large pixel fixture is allocated. It discovers the new file
inside the fixture's native `originals/` folder rather than guessing its blob-hash name or looking for
plaintext pixels in encrypted files. Until the phase actually runs, this helper establishes no
incoming-PNG runtime acceptance and adds no production FFI API.
`RetainedPngFixture` reuses the native worker registry and its public photo-proof checkpoint for
cold offline reopening. Its preparation closes the admitted session before returning; reopening
requires a distinct boot/PID/start marker and verifies the complete selector, SHA-256 and actual
decoded dimensions. The runner acknowledges host and external-node exit before the cold read,
then restores the node and attempts fixture-only cleanup even when the read fails. An uncertain
stop acknowledgement fails without issuing another node command. PNG node acknowledgements use
`png-node-stop.txt`/`png-node-start.txt`, preserving evidence separately from later worker phases.
Cache-file baselines are captured before host submission so an early native consumer cannot erase
the observation window. Actual JNI/offline execution of this retained path remains pending CI.

## Native desktop sticker exchange

The loopback two-client desktop scenario now includes real File/TAR import, selection in the
saved-pack picker, typed received history and emoji/name fallback after individual-media expiry.
The image check accepts either terminal absence or a retryable transport-failure message, while
requiring the safe metadata and rejecting pixels in both cases.
The runner advances attachment deadlines and quarantines only the isolated sender's generated
blob files to model completed expiry, without waiting for node maintenance or changing signed
messages. The other client clicks Add pack while the sender process is stopped, verifies durable
waiting, then saves the answer after the sender relaunches and sends from that pack. Both clients
stay running during this exchange: the sender completes only after receiving the saved-pack reply,
so a deferred response can retry through completed native mailbox passes. If both peers fail,
the runner reports both errors, with the sender's failure first. Linux launches the sender
in a separate D-Bus session. On macOS and Windows the UI-smoke sticker answer and link-wait
processes bypass single-instance registration so a second client can launch alongside them. On
Windows both processes also receive test-only WebView2 switches that disable background timer,
occluded-window and renderer throttling, keeping their deadlines active while the windows overlap.
Another
restart verifies the reply and hidden control-packet projection. Request/image controllers are
awaited through DOM changes and deadlines; native node passes complete before the next check.
The post-restart recovery deadline covers the selection circuit's 60-second cooldown.
The desktop accessibility width audit uses the configured minimum height so a narrow
window can fit the current display. The Android signed readback assertion waits for publication
and for the activity keyboard to close, then scrolls and observes the result in the current
viewport under a separate deadline. The successful observation is the visibility assertion.
These steps execute in the native desktop CI suites; prepared
WebKit runs with mocked IPC establish controller behavior only. Release size comes from CI
artifacts, not a local native build.

## What is tested

The UI suites exercise the native clients (`clients/android/`, `clients/ios/`, `clients/macos/`,
`clients/linux/`, `clients/windows/`). Named test results establish their scoped acceptance, not
complete feature parity (see [ci-matrix.md](../development/ci-matrix.md#acceptance-limits)). Shared
iOS unit tests also check per-slot Keychain wrapping account isolation and network draft
file separation/corruption. They verify that erasing one UUID wrapping item leaves another slot
and the legacy account readable, and that a valid deleting tombstone remains visible when its
slot directory is missing while malformed or symlink markers are refused. Native tests also
check confirmed removal, unknown-file and damaged-slot refusal, survivor key/draft isolation,
legacy-account preservation, failed or incomplete Keychain erase with a visible deleting
candidate, confirmation recheck on retry, and retry after partial file cleanup. iOS UI
tests cancel removal, then confirm it, select the surviving Peer ID in the picker and reopen it
after restart. A shared native unit test also reopens the surviving slot after another slot is
removed and checks its active and draft network files plus stable Peer ID. The iOS UI suite
also verifies Russian removal labels and that the double-length pseudo-language confirmation
remains hittable. The removal alert is presented from the stable Settings screen, outside its
conditional scrolling section.
Shared native unit tests additionally check that an unreadable slot cannot
replace the active selection and that a lost selected Keychain item produces recovery without
creating another key. An isolated debug UI fixture corrupts only the wrapped key file after
creation: the iOS UI suite checks the Russian unavailable label, hidden Remove action, and
recovery after restart with Retry but no implicit Create. `IdentityRecoveryTests` on iOS
seeds a legacy root identity, a malformed pointer, a missing slot or legacy key and a
pending slot in the isolated root (`--ui-test-identity-fixture=`), then checks a stable Peer ID or
recovery without Create across a relaunch. A shared native unit test also checks
that UUID profile drafts stay separate and a peer-named root draft is copied once into its slot.
The migration test also removes the slot and checks that its slot draft is cleaned while the old
root copy remains unchanged.
Another shared unit test checks that empty birth parts stay absent, yearless February 29 is valid,
and an impossible full date is rejected through the Rust UniFFI assessment.
The Apple preview model test checks that every unset field stays unpublished, partial birth parts
are preserved, and an available year produces ordered inclusive age bounds.
The preview screen is reached from the editor without an attestation; native Apple UI checks
remain in CI.
The Apple draft adapter unit test imports old JSON without deleting it, confirms `client.db` takes
precedence on later loads, and checks that another identity keeps an independent empty draft.
The Apple publication view maps the Rust signed readback to a separate, immutable snapshot before
rendering the version and public fields. The iOS UI tests save a birth month, restart,
see a localized publish failure in Russian and the double-length pseudo-language with fresh
confirmations required, then publish to the local node and find the signed readback with only the
saved fields and version 1.
No suite
exercises messaging, matching or video. The tests check launch, render, app identity and close;
the Android and iOS UI tests and the shared desktop smoke also check that the peer ID is 64
lowercase hex characters. Desktop smoke chooses each storage mode and verifies the same Peer ID
after a second launch. Before Create it checks the first-run screen: the recommended available
store is preselected, a choice alone creates nothing, no identity action is shown and no element
with the `hidden` attribute is rendered; the ready screen repeats the last two checks. File-mode cases check the visible key-file path and backup guidance;
system-mode cases check that no file path is shown. The Android UI test also recreates the activity and
checks that the peer ID, unwrapped again from the stored identity key, stays the same; the
iOS `testRelaunchKeepsPeerId` relaunches the app for the same check.
The iOS search test waits for the keyboard to dismiss after picking Berlin before running the search.

The Android place picker test picks Germany, refuses to save unlisted text, picks Berlin from
the "Berl" suggestions, checks the country and place in the publish dialog, then clears the
country and checks both are gone from the dialog. The iOS `testPlacePickerSavesOnlyASuggestedPlace` searches for
Germany, refuses unlisted text and picks Berlin from the "Berl" suggestions. After the save
acknowledgment, it measures the enabled preview button and window together in each accessibility
snapshot and taps the center once their relative geometry is stable. It waits separately for
preview navigation, then checks the loaded country and place rows. Reveal only renews
its scroll deadline when it observes a new accessibility layout. The iOS failed-publication
journey reveals the current Prepare action and reset adult confirmation separately after it reads
the localized error.
Android profile tests also check exact retained input after native rejection: invalid/nonnumeric
height, overlong or bidi-control About text, and reversed/nonnumeric seeking ages. Publishing stays
disabled for these unsaved edits; assertions follow the completed-save signal rather than elapsed time.
The Android publish test checks that closing the dialog clears both confirmations and an unsaved
edit disables publishing until saved, then confirms both, runs the proof without an active network
and expects the localized not-connected failure, retry label and cleared confirmations. Consent
checks wait for the dialog preview, invoke the tagged checkbox actions, verify each checked state
and require the public-disclosure prompt after adult consent alone. The visibility test waits for
the cancelled dialog to close, checks that the signed version did not change, then waits for a new
signed readback after opening and consenting again.
A second Android publish test checks and activates the emulator runner's loopback node
(`10.0.2.2:33445`), publishes a saved draft and expects the signed readback on the form, then deletes the
`network` and `network-draft` files so the other tests still start without an active network.

Native search adapter tests retain offered-field/error fixtures and cover raw BOM/NBSP blanks,
hidden malformed input, numeric overflow and non-desktop whitespace. The iOS adapter's exact height
conditions avoid date-dependent age expectations; native iOS CI must execute the Swift cases.

Android draft-submission tests also pass an absent edit target to the production send path with
an observed coroutine queue. It must dispatch no operation and preserve the edited text, held draft,
target and status. The unopened presentation owner never accesses native storage; failure cleanup
cancels and drains queued work instead of relying on timing.

Android photo-confirmation regression tests invoke the production dialog's semantic callbacks
before recomposition: Send/Send/Cancel must retain one admitted draft, and Cancel/Send must leave
no draft or busy operation. Sender start/release signals control refusal and queued retry;
each transition has its own failure deadline. The callbacks check current state even before
disabled buttons have recomposed. These fixtures do not exercise the OS picker, photo sanitization
or real node delivery; authored/compiled tests still require device execution.

Host Rust tests also call the public native photo history/original exports over trusted stored
metadata and a sealed cache. They check mixed ordering, reopening offline, full message selectors,
block/clear refusal, malformed image framing or descriptor geometry, and a torn cache without
changing MLS/outbox state. These Store fixtures do not prove upload, MLS receive or JNI execution.
Android `AppLockLifecycleTests` exercises the core timer through the production native facade.
Its injected monotonic clock preserves quick-return, exact grace/idle expiration, late-input,
enrollment and clear assertions without sleeps; every fixture closes its native handle.
Android `NativeOriginalDecodeTests` passes directly encoded PNG and JPEG originals through the
production `ImageDecoder` and JNI header plan, checks actual dimensions and rejects truncated
format signatures with the existing safe error. It does not run outgoing preparation, which
would convert PNG into JPEG, and does not prove peer transport or sealed-cache admission.
Android `NativePhotoExchangeTests` uses two native sessions on the suite's external node to
submit and receive a JPEG, select its full message identity and decode identical original bytes
through the production Android decoder. It checks wrong selectors and cached-original refusal
after Block/Clear. Execution requires instrumentation; this does not cover forged incoming PNG
metadata or offline reopening.

The retained worker fixture prepares a separate incoming JPEG through the shared core,
fetches it through JNI and decodes it with the production Android decoder. Its pair-bound
atomic record keeps the full public selector, original SHA-256 and dimensions.
The queued reopen phases verify those exact bytes and dimensions while the host's
external node is stopped, including after guest reboot and APK upgrade. Before taking the
node offline, the worker fixture acknowledges one search projection and publishes a changed
profile for the same owner within the ordinary retry window. The independent PNG lifecycle
runs during that window. After reboot, the probe waits for Android to report the current
user unlocked and verifies both persisted jobs before instrumentation can recreate them.
The offline phases compare the original owner's native search deadline across reboot and
APK upgrade, with separate reports for the checks before and after reboot.
During the reboot checks, a second test identity is temporarily selected to verify that
selection does not retarget the original queue. After node recovery, instrumentation uses
the recorded native deadline to dispatch the restored search job and checks its acknowledgement
and the exact tagged projection from a second identity. The CI emulator requires a forced
dispatch because its guest network is unvalidated. The existing
queued-text, identity/inventory and scheduled-worker checks remain. After both peers initialize and
publish, the record also captures their current public device keys through the offline native device
directory. Every reopen compares both keys; absent, replaced or swapped proof fails without creating
credentials or contacting a node. The external node key has a 22-bit proof, while node admission and
preparation accept 8-bit test traffic; fresh receive phases preserve process defaults. This is not a
claim that explicit-seed client mailbox dialing enforces discovery proof minima. Checkpoint tests
reject replaced device keys, swapped owners and malformed or overflowing dimensions. These assertions require actual instrumentation; they add no Android node
or separate emulator lane. The external PNG peer returns a command error before closing so
instrumentation can distinguish a rejected command from an unexpected disconnect.

Core lookup tests additionally distinguish equal author/ID values across two groups. Shared
original tests cover JPEG/PNG, unspecified and mismatched dimensions, literal sealed-byte/pixel
boundaries, cache validation, block/clear during a selected fetch, owner isolation and deterministic
cache write failure. A valid 1×1 Adam7 PNG fixture checks admission of both interlace methods
and refusal of reserved methods with corrected header CRCs. Public native tests reopen both
JPEG and PNG with unspecified geometry offline.
These tests do not exercise actual platform image decoders. Shared prepared-photo tests cover
outgoing descriptor/encryption roundtrips, JPEG geometry, optional preview and separate chat/profile
budgets. Public native photo-submission tests require own/blocked/non-open/unpublished, malformed
input and no-network refusals to preserve exact history, sealed MLS state and outbox bytes through
both strict and committed-result exports; these are pre-upload boundaries, not live node acceptance.
A separate loopback libp2p responder exercises the public photo submission over actual signed
attach/blob/mailbox requests: upload FULL/TooLarge preserves state, post-upload mailbox refusal
retains one ID and exact retry bytes after reopening, and accepted submission fetches the exact
uploaded original before reopening its sealed cache offline. Listener readiness and completed wire
responses drive transitions; unrelated swarm traffic does not renew failure deadlines. Queue retry
uses a fresh responder after disk reopening, and stop signals plus thread joins own teardown.
This controlled responder does not prove production node quotas/auth policy, peer MLS receive or JNI.
Sticker metadata projection tests compare records with and without an embedded encrypted transport
descriptor and require identical safe metadata. They do not fetch or decode the opaque source and
do not establish tag-14 wire handling, Android mixed-history rendering or native emoji layout.
The embedded
desktop photo-identity regression holds one original response while completing the other group,
then releases it and redraws both from a warm cache; it checks full IPC selectors and routing
through completion promises without sleeps or pixel-color locators.

The link-destination cases in Apple's `ChatsUITests` send a message whose link label differs from
its target in English and Russian. They wait for the rendered host caption and check the ASCII
and Unicode forms of the target.

The iOS profile publication tests submit the birth-month field through the native keyboard and
await its dismissal before scrolling to Save.

Settings evidence reads the actual SwiftUI text size from the settings content and exposes it
through the fixture's navigation control. The profile-sharing rejection fixture exposes an
accessible, plain-styled sending control so XCTest can trigger failure before a real send retry.

The iOS identity persistence tests create a real slot, then inject a synthetic durability
detail at the successful storage boundary in a debug fixture build. They check that the localized
message appears and the synthetic detail stays out of the interface. They capture the notice and
acknowledgement geometry in English and Russian at accessibility text size, and verify
acknowledgement leaves the selected identity visible.

The Apple two-peer test (`ChatsUITests`) cannot reach the FFI from the XCUITest process, so the DEBUG
launch argument `--ui-test-chat-peer` hosts the second identity inside the app under test
(`ChatTestPeer.swift`) and shortens the mailbox poll to 5 s. The peer sends a first message once the
app's profile is listed, and confirms the app's reply with a message of its own, which the test waits
for. The same open chat exercises the empty recent-sticker picker and its return to the composer
using the rendered empty row, enabled Cancel button and sheet dismissal as transition signals.
The sticker exchange test passes the Android test archive from the XCUITest bundle to the DEBUG
peer. After replying, it reopens the accepted conversation and checks keyboard dismissal before
requesting the incoming pack. The debug fixture pauses the peer until XCTest captures and taps
the plain localized waiting status. It waits for the saved state, sends the sticker from the picker
and waits for a text acknowledgement from the peer after it reads the returned sticker. It
then removes the saved pack in Settings and checks that its management row disappears.
The English and Russian runs retain XCTest screenshots of the expired media, waiting request,
saved state, populated picker and management row. The iOS chats job exports these ten images
and their measured element and viewport geometry with checkout and binary provenance.
Each required state has its own screenshot and receipt. The exporter rejects a manifest that
reuses an exported file across entries. Localized geometry requires a nonempty element rectangle
inside the measured viewport, allowing up to two ULPs from independent native coordinate sums at
an edge, plus the expected locale and observed Accessibility Medium text size. Larger excursions
still fail.
Profile-sharing evidence uses the same receipt checks for all captured states.
When no other chat is open, the empty state asks the person to start a chat and share the profile.
The iOS photo checks reopen Settings after relaunch to verify the saved download policy and
check the seven-day retention explanation. The metered chat journey observes the inline preview,
requests the original, and waits for the viewer to render it. The peer gallery checks original
rendering after a manual request on a metered network and automatically on an unmetered network.
The chat and gallery transition tests start on metered networks, inject an unmetered report
through the app's network observer, and wait for the original to render on the same screen.
The chat photo and forwarding tests share the published-owner setup. The fixture publishes
on the local node, leaving the editor consent flow to the dedicated Profile tests.
With `--ui-test-chat-peer-likes` the peer likes the app's identity instead and stops, so the test
can like back from Liked you. The presence test observes System Settings taking the foreground,
reactivates DYApp, and waits for the matched peer to acknowledge the new presence.
With `--ui-test-chat-peer-shares` the peer confirms with the link to its own profile.
`--ui-test-metered-network` and `--ui-test-unmetered-network` replace the real network report,
because a runner's network must not decide whether the offer to load a full photo appears.
Release builds compile none of this. The peer's `NSLog` lines reach neither `tests.log` nor the
result bundle, so `apple-test-in-ci.py` saves them as `chat-peer.log`, including Sticker permission
fixture failures. Failed iOS jobs retain this log in the compact failure-summary artifact.
The iOS native XCTest shard uses the same loopback mailbox refusal for `outbox_retry` and verifies
the received logical ID against the queued write. The Apple runner keeps its bounded stage records
in `chat-peer.log` and the daemon reload receipts in `mailbox-refusal.log`.
The native traffic test checks the loopback node's NotFound response for a fresh unpublished
identity before comparing the measured request and response bytes across identity slots.
The enlarged chat-list test waits for the Back button on the chat screen before tapping it.
The employer search test submits the company field and waits for keyboard dismissal before
selecting the filter. The range validation test observes keyboard focus and the empty or replaced
value before each submission, then waits for that query's expected error or verified sample.
The cache confirmation test reveals Clear again after dismissing its alert.
The invalid-network evidence test captures the result before scrolling to check that Continue
is disabled.

On an XCTest background-assertion timeout, `launch-assertion.log` captures simulator
RunningBoard, SpringBoard and test manager events for the app. An XCTest failure to terminate
`com.dyapp.ios` captures related simulator events in `termination-failure.log`, including launchd.
CI includes both logs in the small iOS failure summary artifact. The same artifact records
fixture-only invitation Start and retired-opening events without including invitation codes.
The debug and Release cold-start producer jobs retain their top-level build logs separately as
`apple-ios-build` and `apple-ios-startup-build`. The Release cold-start `build-for-testing`
command sets `ENABLE_TESTING=YES` and passes `-enable-testing -DIOS_UI_TESTING` to Swift so its
unit-test bundles can use `@testable import` and test-only fixtures. Simulator installation and
fixture checks select the app for the active Debug/Release configuration instead of an ambiguous
glob; a missing app reports the actual candidates. Release logs are archived
recursively from the isolated report directory. A failed
build command also reports compiler and linker diagnostics that occurred before its final 4 KiB
log tail.

Android `AppPinInputTests` exercise the actual secure field through the common native PIN-input
policy: ASCII filtering, the independent 64-digit cap, five/six-digit readiness, retained
confirmation-error priority and raw invalid-authentication refusal. Input replacement and current
Compose semantics drive each step; the existing native lock tests still cover verifier records,
attempt limits and actual unlock/settings transitions.

The Android two-peer chat tests (`TwoPeerChatTests.kt`) publish the app's identity on that node and
drive a second identity, `TestPeer`, through the FFI inside the test process: its own folder in the
app cache, its own Keystore alias, the same node and a published profile. The peer sends a text;
the app opens it from its Chats request row and replies, and the peer receives the reply. In a
second test the peer likes the app's identity; the app opens it from Liked you, likes back to
match, messages, edits and deletes the text, and the peer receives each change; the app then
blocks the peer and Chats shows the block note. Opening a matched chat or returning from profile
sharing first awaits the history's explicit state semantics, then asserts the expected Open state
and waits separately for composing to be enabled. Navigation and disabled controls do not prove
snapshot completion. On a shared-card failure the test retains a bounded own-process JVM stack
summary; it does not request another app-native admission while diagnosing a blocked load.
The profile-sharing journey also selects a new identity, opens a third profile from a
received like and waits for the empty destination state. The first identity's open chat must
never appear in the new identity's sharing dialog.
The standard Android visual job also collects `profile-share.tar` for each viewport width,
with English and Russian frames of the empty, eligible, sending, failed and sent dialog states.
Android publishes local chat history before sending network read receipts. Refreshes coalesce behind
an active local read instead of cancelling it; changing the conversation cancels its presentation
owner, so a late native result cannot update the new conversation. `ChatReadEffectsTests` control
read and acknowledgement completion independently: refresh during a read, delayed receipt delivery,
late completion after owner replacement, and a failed read followed by a successful refresh.
`TestPeer.awaitMessage` checks applied history and advances through completed synchronous FFI
mailbox receives, without an artificial polling delay. Receive/history errors fail immediately.
Each message/edit/delete transition starts a fresh monotonic failure deadline; a late operation
cannot satisfy it. The deadline is checked between completed FFI stages, not a cancellation of
an in-flight native call; network requests retain their own core timeouts. `PeerTransitionTests`
uses an injected clock to cover deadline reset, late completion and error propagation without
waiting for real time. Android instrumentation CI must also run the real two-peer journeys.
The request journey records `DYAPP_UI_TIMING` monotonic events for peer submission return,
read-only persistence confirmation, request-row visibility and rendered thread text. A
`MailStorageSignal` wakes the history read without triggering receive, so these events distinguish
mail application from Compose rendering and provide a baseline before changing the foreground
receive cadence. iOS `NetworkResumeTests` checks that only the active scene phase requests the
shared selection resume and that the UniFFI call is available, without new probe traffic.
`GroupScreenTests` covers group messages, system events and mentions in English and Russian;
`ChatsScreenTests` verifies that opening a group does not invoke the 1:1 route. `GroupWriteEditorTests`
covers localized create/join/add/invite/approval actions, required inputs, maximum-use validation and single
submission; `GroupWriteStateTests` rejects retired/replaced-opening completions and duplicate
submissions. The async `GroupScreen` is keyed by group and feed version to prevent stale-result
repainting. Rust `GroupFeed` tests cover current-message projection and group isolation.
`GroupMembersTests` checks the owner/admin action matrix and full-target confirmation.
`NativeGroupWritesTests` drives three real UniFFI peers through creation/Welcome, invite request,
approval/Commit, ordinary-member refusal and approval replay on the loopback daemon.
`NativeMemberManagementTests` extends this to four peers: owner role/ban, admin add/remove,
owner-only and ordinary-member refusals, membership epochs and replay. Their native execution
remains an Android instrumentation acceptance gate. iOS `GroupTests` covers every event kind and
target fallback. `NativeGroupFeedTests` creates a real 16-byte group, checks its list/Welcome and
reads the Created event through `ChatFeed`; `GroupUITests` opens the real app-side fixture in English
and Russian at accessibility text size and returns through Back. `GroupWriteStateTests` covers
retired/replaced openings, duplicate submissions, validation, failure/retry and exact clipboard
values. `NativeGroupWritesTests` drives three peers through create/Welcome, invite request,
approval/Commit, ordinary refusal and replay. `GroupUITests` also creates a real group and invite,
copies its link and checks join-required validation. `GroupMembersTests` verifies owner/admin/self/
removed action dispositions and Add input. `NativeMemberManagementTests` drives four peers through
admin add/remove, owner promote/demote/ban, owner-only and ordinary refusals, exact epochs and replay.
The UI removal journey checks the full target and post-Commit actions. Their XCTest execution remains
an iOS acceptance gate.
`NativeLinkReceiverTests` exercise real JNI and Android credential callbacks for source-bound
invitation creation, non-blocking idle ownership, cancellation before installation, missing active
network and stale-source rejection. The owner-side JNI case checks malformed/expired/valid code
projection and rejects profile A→B→A with the exact view-change error before a private store appears.
Successful wire reception and callback interruption are also covered by the shared Rust
mailbox/registry fixtures. The FFI package additionally drives native poll/install/result through
actual signed mailbox fetch/ack requests carrying authenticated link ciphertext. It checks retained
success after selection changes and typed destination failure after platform wrapping refusal,
then stops the responder before terminal retries. This package-local coverage must reject replacing
`MobileLinkReceiver::result` with `Ok(None)`; Android-only acceptance does not cover that mutant.
`NativeLinkJourneyTests` uses two isolated native registries and the existing CI node: owner
publication, explicit approval, authenticated reception, and normal pending-link enrollment through
`MobileLinkRecovery`. Owner approval now enters the receiving code through production Account →
Devices dialogs and their real native worker. Before creating that code, the test awaits the owner's
verified directory and available entry so initial UI/network setup does not consume invitation
lifetime. It checks original identity and normalized code display/copy, full-control/physical-possession
warnings and actual sending completion before retaining every receiver/import/enrollment assertion.
Owner approval and later revocation share one Compose root with fresh route/scene references.
Each phase awaits actual native handle release before fixture cleanup; no extra node or link setup,
automatic transfer retry or weakened receiver assertion is added. It first opens the normal linked chat session,
which preserves the received device and bootstraps only local session state. It verifies an empty
contact note and favorite list before import, completion followed by an idle retry, then the original
nonempty note and saved favorite flag. `verifyNativeOwnPrivateSync` then observes an actual receive
change in this isolated no-contact-traffic fixture (the own-group Welcome), before staging later
favorite/note updates in opposite directions. Each exchange awaits exact native values through normal
receive completions with a fresh failure deadline; no relink, extra snapshot or guessed receive count
establishes readiness. Source/lint checks do not establish this actual JNI runtime acceptance.
It then reads both native device directories, identifies each current device by the core marker,
revokes the linked device through the owner, and requires both readbacks to retain only the original
public device key. Neither phone hosts a node. The test uses completed native steps and fresh
transition deadlines; its real JNI runtime result and the planned native screen journey remain
separate acceptance. Directory reads do not perform cleanup. The journey additionally requires
readable-mailbox probes to return no cleanup capability, switches to the recipient's other profile,
then completes verified cleanup through the same Kotlin adapter used by both receive paths. A
second adapter call has no authority to recreate the removed context. Only the linked slot disappears;
the other selected identity still opens. Native package tests separately retain duplicate/concurrent
capability outcomes. This cleanup extension needs its own actual CI runtime proof.
`LinkApprovalWorkerTests` and `LinkApprovalLifetimeTests` cover the owner-approval IO adapter with
controlled native-shaped calls. They check core-provided malformed/expired refusal, immutable normalized
public targets, exact opening admission, explicit preparation retry, uncertainty retained after later
expiry, and retirement during both preparation and send. Cancelling a UI waiter cannot cancel the
admitted send or close its handle early; a successor session remains unchanged and each handle closes
once. Completion signals and per-transition failure deadlines replace timing guesses. These tests
require Android instrumentation CI; they do not prove generated binding compilation, actual transfer
or the production owner-approval widgets. The input dialog reuses the localized `owner_link`
resource for its title; Kotlin source lint cannot validate generated `R.string` names.
`LinkApprovalUITests` and `LinkApprovalUILifetimeTests` drive those production dialogs using controlled
native-shaped completions. They assert the original public target and full-control warnings, explicit
consent, partial failure followed by expiry, first-input expiry, acknowledged send and no repeat.
A blocked send disables Cancel/submit and ignores native Back. Replacing the actual opened owner
retires the old dialog; its saved open/submit/dismiss callbacks cannot change an equal successor.
These tests use actual semantics, scroll geometry and completion signals. Existence assertions stay
receiver calls on `SemanticsNodeInteraction`; importing them as top-level extensions fails test-APK
compilation even when main-source CodeQL and source lint pass. Full native EN/RU visual
review and the existing real two-device UI/JNI journey remain separate acceptance.
The owner visual fixtures provide twelve controlled native-shaped outcomes through production
dialog controls, one reusable Compose root, matching EN/RU resources and font configuration, and
completion-owned worker retirement. They never overwrite presentation StateFlows or host a node.
Before real Send/Retry clicks, the visual driver waits for the current Cancel focus restored by the
production completion effect. The worker state alone does not establish native focus readiness.
The ordinary large-text regression physically clicks Send after preparation and requires expiry,
zero sends, the refusal UI and an actual text-scale witness.
This foundation does not establish native authorization, transfer, rendered visual acceptance or
real IME/editor scrolling.
The phase-only `OwnerApprovalVisualTests` requires instrumentation arguments `ownerVisual=1`,
`sourceSha=<40-hex producer commit>` and `expectedWidth=360|412`; ordinary instrumentation excludes
it. A fresh device is required for each width. EN/RU, light/dark and 100/200% font variants produce
top/bottom dialog PNG images and a completion manifest under `files/owner-approval-visual/<width>/`.
Compose PixelCopy captures the dialog. Every captured text layout must report the requested
fontScale; each frame records `actual_font_scale` and `actual_density` from TextLayoutResult.
Owner, receiving and IME archive validation rejects missing, nonfinite or mismatched witnesses.
`LocalizedDialogScaleTests` checks refusal of a bare composition-only override and verifies genuine
1→2→1 dialog scaling while remembered edits and the Activity picker registry survive. The test
context uses a configured parent View without changing global OS settings. Earlier PNG inventories
without effective-scale witnesses do not establish enlarged-dialog acceptance.
Actual paragraph layouts and live scroll viewports establish text geometry; public identifier
semantics retain raw copy values while exposing grouped glyph layout.
Each preparation/operation transition moves safe focus back to Cancel before subsequent input.
Completed validation status/failure also restores focus: a fast worker may finish before Compose
renders its busy state. `LinkApprovalFocusTests` forces that ordering by completing the IO-only
worker within one UI turn, then checks Cancel focus and absence of preparation/transfer.
Visual state waits use `awaitSnapshot` to drive Compose effects while observing session completion;
blocked fixture operations use their explicit entered signal, with a fresh failure deadline per step.
The keyboard-disabled baseline does not establish real IME or internal editor scrolling, native
authorization, transfer, or completed visual acceptance. The manual `android-visual` workflow
consumes the exact producer APK artifact; source-bound native image review still requires an actual
completed run. Source lint cannot establish runtime success.
`tests/scripts/android_visual_producer.py` validates saved GitHub producer/job/artifact API metadata.
It requires a same-repository main push/manual `ci.yml` run, exactly one successful matching Android
build and an unexpired source-matching runtime artifact with its digest. Unrelated queued Apple jobs
do not prevent this validation. Keep the API receipts beside `validated.json` for provenance.
Each visual runner checks the raw ZIP against that digest before opening it and stages only the
application and instrumentation APKs. `verified-apks.json` records the producer run, source commit,
artifact ID, archive digest and both APK digests. `runner-head.txt` records the main tooling commit
separately. The APKs execute inside the isolated emulator. If trusted tooling is incompatible with a
historical APK, obtain a compatible main producer run.
`android-visual-collect.sh` first completes `tar` through `adb shell` with its remote exit
status, keeping shell diagnostics separate, then transfers the completed file through `exec-out cat`.
A remote SHA-256 record must match the exact transferred bytes: `exec-out` itself does not carry the
remote command's exit status, and a tar reader may ignore trailing diagnostics after a valid archive.
A missing/malformed digest or mismatch fails collection while retaining the raw evidence.
An unentered phase retains its collection diagnostic without publishing a fake archive. A real
transfer failure keeps partial bytes and a nonzero status; collection failure also fails an otherwise
successful capture, while an earlier instrumentation failure keeps its original status.
`tests/scripts/android_visual_archive.py` reads the collected native tar into a fresh directory,
allowing only regular PNG/manifest files for the requested width with bounded sizes and no duplicate
paths or links. It retains partial safe frames before rejecting an incomplete manifest. Successful
validation requires all twelve states × two languages × two themes × two font sizes × two scroll
edges (192 frames per width), matching source/viewport and PNG header dimensions. This checks evidence
integrity and coverage, not the visual quality of the rendered screens or the real IME behavior.
Run `gh workflow run android-visual.yml -f producer_run=RUN_ID` after that main CI run's Android
build succeeds. The default `suite=standard` retains owner, receiving and IME coverage; pass
`-f suite=comparison` for the separate complete-form matrix, using a producer that contains
`LinkReviewVisualTests`. Use `-f suite=views` or `-f suite=updates` for their independent matrices.
The suites keep independent native archives and validations. Each width gets a fresh KVM emulator without host nodes or network peers. The workflow
checks out the exact producer for toolchain inputs and records the current trusted runner separately;
it never rebuilds APKs. Live density determines the physical viewport, and instrumentation requires
the requested dp width. The keyboard-disabled rendering phase has no submission retries. Always-run
collection retains logs, raw tar and safe partial frames; successful validation requires complete
manifests. Artifacts are `android-visual-producer` and `android-visual-360|412`. Ordinary CI does not
run this matrix; real two-device transfer and real-IME review remain separate blockers.
The phase-only `OwnerApprovalImeTests` fixture requires `ownerIme=1`, `sourceSha` and
`expectedWidth` with the software keyboard enabled. It drives EN/RU, both themes and 100/200% fonts,
selects the beginning/middle/end of the unchanged full code, and waits for native IME visibility.
Android accessibility character-location rectangles and the real dialog window origin/visible frame
establish glyph and control positions; full glyph dimensions come from the current native
`TextLayoutResult`, not inferred TextField padding. Each width records
24 dialog frames plus measured screen coordinates under `files/owner-approval-ime/<width>/`.
Its preparation fixture rejects any changed input. The manual workflow enables and selects the
native LatinIME for this separate phase, retains its own instrumentation log and tar, and validates
24 complete frames with finite, nonempty glyph/control rectangles inside the recorded visible frame.
Authoring these checks does not establish that the runtime passed.
Owner approval feedback uses the first actual laid-out message line with window/layout readiness
and the platform bring-into-view callback; safe footer focus alone cannot reveal a separate
scrolling body. A new opening starts a fresh body scroll state. `LinkApprovalOutcomeTests` holds
an admitted send, then releases success or uncertain failure without test-driven scrolling;
EN/RU at both actual scales must expose the current feedback. An IO-only repeat completes before
Compose can observe SEND, so equal rendered strings must not hide a new native delivery result.
The tests preserve the original target and
refuse expired/unavailable retry. A large-text negative control scrolls back to the identifiers
and requires the same current-geometry detector to reject the hidden outcome; user scrolling
must not trigger a feedback-reveal loop. Native runtime and fresh visual review remain required.

Dedicated visual instrumentation opts into `--phase-callbacks`. A `DYAppVisual` status callback
renews the failure deadline only for the active JUnit class/method and the next completed case.
Callbacks are emitted after scene/worker cleanup; duplicates, gaps, unrelated logs and late callbacks
do not renew the deadline. They do not count as JUnit completion or prove a passing test. Normal
instrumentation ignores these callbacks unless explicitly enabled.
`DeviceDirectoryWorkerTests` and `DeviceDirectoryFailureTests` exercise the presentation adapter with
controlled native-shaped completions. They retain original public targets across mutable DTO input,
reject stale/forged confirmation openings, retire a view during an admitted call, cancel its UI waiter
and require exactly-once close after completion. A successor view remains unchanged. Partial write
failure, acknowledged success and later cached-read failure remain distinct, without automatic retry.
The same real link journey now confirms revocation through the production Account Devices menu,
retained native screen session and scrollable target dialog instead of calling revoke directly. It
checks the saved menu count independently of the verified remote list, current-row refusal, exact
raw-key display/copy and a matching completion signal, then retains all prior remote-directory,
mailbox cleanup and unrelated-profile checks. Row lookup uses the immutable raw key and current
semantics/scroll geometry. Clipboard verification also awaits the dialog's WindowInfo-driven Cancel
focus before reading the foreground clipboard. Each StateFlow phase has its own failure deadline;
no extra link setup or remote-submission retry is added. This widget extension requires fresh actual CI runtime evidence.
`NativeReceiveUiJourneyTests` complements that unchanged owner-screen journey with production
receiving controls and their actual native store/factory/polling. It starts the invitation through UI,
checks the core-provided code/QR, receives a real counterpart transfer, and finishes enrollment through
its button. The counterpart uses the real native sender directly; owner widgets remain covered by the
original journey. Private note/favorite import, pending completion and the prior recipient profile
are checked separately. No direct receive/install or enrollment-resume call substitutes for the UI
operation; a final readback verifies that no pending completion remains. This new path requires its own
first-pass exact-source CI runtime acceptance.
`DeviceDirectoryUITests` additionally drives the actual Compose controls around controlled native-shaped
calls and the real common collection pager. It checks the immutable displayed target, no current-row
Disconnect, partial-failure Retry, acknowledged success alongside cache failure and an old dialog
callback after an equal successor screen replaces its owner. Native writes are held by explicit
completion gates; observer deadlines reset per transition, and row clicks use current scroll geometry.
An additional controlled case keeps the row count at zero while changing only the core-projected
source from Saved to Remote: captions must distinguish saved fallback from a truly empty verified
directory, without inventing revocation completion. The empty verified caption directs the user
to the enabled **Refresh list** action. These controlled cases do not prove real network authorization
or full native visual acceptance.
Controlled `DeviceOwnerPrompt` fixtures cover successful, deferred and refused authentication at
the real Compose commit controls. Link approval proves no transfer before authentication, no commit
after refusal, a fresh prompt on retry and no authority from a replaced owner's delayed success.
Device revocation similarly preserves its exact target after refusal; identity-removal journeys
count distinct prompts for initial withdrawal, offline Retry and Remove anyway and prove refusal
keeps the key. MainActivity tests reinstall the controlled prompt after `scenario.recreate()`,
which creates a new activity instance. The dedicated system app-lock guest still exercises the
actual AOSP credential UI.
`NativePrivateContactTests` separately invokes the actual JNI favorite/note APIs without a profile
fetch or counterpart mailbox. It reopens native storage, checks identity isolation and exact Unicode
text, and requires private-only mutations to leave public draft, likes and chat state unchanged.
Typed invalid/own/text/blocked refusals preserve existing values; blocked favorites remain removable
and private notes remain readable/editable/clearable. These assertions do not replace the planned
Android favorite-list and note-editor screen journeys or their own-device incremental-sync evidence.
The core protocol case `common_maintenance_starts_one_group_and_syncs_private_changes` uses the real
node and mailbox-ordered own-device pair. It drives the shared maintenance entry point, checks that
only the eligible device starts a group and repeated maintenance keeps it, then exchanges private
changes in both directions. Favorites and note readbacks extend the existing block/mute/name/pass
checks; no sleep or wall-clock turn delay admits a transition. Common owner-admission model cases
also preserve a higher-version unpublished draft, equal/newer cached authority and ordinary clocks
across reopen, reject wrong owner and obsolete context generations, and keep authorized account
tombstones separate from search-only withdrawals. Revocation admission is not a key-cleanup command.
`IdentityActionsTests` additionally gates an admitted switch and delivers a late cleanup completion;
the old source cannot replace the new screen. Batch cases retain a matching completion even when a
different slot completed later, preserve its durability diagnostic, and acknowledge only the observed
batch without dropping newer events. These presentation cases do not prove actual JNI cleanup.
The native directory protocol regression gates the existing real signed-profile responder at its
request callback. The chat lock must remain admitted until response completion, then become available
while the idle handle still exists. A newer empty remote directory leaves the editable draft, package
stock, publication count and platform credentials unchanged; every transition uses completion signals.
`ChatStickerHistoryTests` exercise the existing mixed-history fallback through `MediaChatContent`
with adjacent text and both own/peer stickers, in English and Russian, under the production
`DYAppTheme` typography and root insets. Literal long pack names are located through semantic
list scrolling and checked against measured line bounds, complete text offsets and ellipsis state.
The vertical overflow guard remains; paragraph-container width alone does not establish clipping.
`TextLayoutAssertionsTests` calibrates the guard with actual wrapping, horizontal/vertical clipping,
max-line truncation and ellipsis. Calibration constraints come from the current natural text size.
A full-size Box gives the constrained child loose minimum dimensions; the root window must not
force the Text back to full width/height. Preconditions retain compact actual layout diagnostics,
without guessed offsets, pixel tolerances or media downloads.
This covers fallback presentation, while native sticker exchange and planned picker/image UI
retain their separate acceptance.
The queued outcome of a send has no two-peer test:
the FFI stages only after it reached the node, so only a node refusing the write could cause it.
Core profile-image tests use bounded framing witnesses for exact byte/pixel limits, distinguish
received originals from the profile editor target and thumbnail side, and reject PNG, empty and
malformed headers before platform decoding. Desktop and common native cache/editor regressions
exercise the same core verdict; image framing admission does not claim successful entropy decoding.

`ChatRulesTests` cover how a staged failure reads and `ChatScreenTests` cover its line.
The iOS and macOS network form UI tests save bootstrap rows and a network name, relaunch the app
in the same isolated slot root, and check that the values reappear in the automatic form while Ready remains
hidden. After a successful local-node Check and Continue, both clients relaunch with the same
Peer ID on Ready; the form is then available through Network connection. Shared unit tests reopen
two UUID slot folders and check that each retains its own draft and active settings.
The Android network draft tests save an invalid row, a closed port (`10.0.2.2:1`) and the local
node pinned to a foreign Peer ID under the name `city`, recreate the activity and expect the same
Peer ID and draft on the automatic form. The test waits for both edited fields and the Save
result before recreating the activity. The check marks the three rows invalid, unreachable and
wrong Peer ID, and the local node under `city` belongs to another network. Continue stays off.
The test retries only if the expected live node's row reports it could not connect. A
second test checks the closed port, retries with the local node, continues to the active state and
recreates the activity onto Ready with the same Peer ID. Both delete the network files afterwards.
`NativeDnsTests` verifies that `DYApplication` supplied the real application context, resolves
`dyapp.test.` through the controlled UDP fixture on `10.0.2.2:53535`, and opens a literal TCP
connection to the existing suite node on `10.0.2.2:33445`. A second case uses the production
empty-resolver fallback before the literal connection. The debug-only UniFFI probe has five-second
lookup and connection deadlines; it is excluded from release builds.
Apple UI tests also open read-only Settings after creation, find the selected inventory row by
accessibility identifier and Peer ID, and verify the network editor link remains available.
They create a second identity, switch back to the first, and relaunch to confirm its Peer ID
persists. The later Settings matrix covers removal and error states. A DEBUG-only
launch argument seeds an invalid draft after explicit identity creation so the tests can check
the visible read error and disabled Save action; release builds ignore this argument.
They also check that a malformed bootstrap address receives an ordered row outcome after Check
and remains available on Retry. Rust's connection-check test and a desktop smoke case interrupt a silent node;
the Apple cancel path belongs to the later Apple failure matrix.
The same native UI cases verify that Continue stays disabled after an invalid row; a shared
unit test verifies that calling Activate then leaves the active settings absent.
The Linux debug UI smoke injects the synthetic raw-frame Canvas consumer, receives four binary
Tauri channel frames each at 360p and 720p, checks the final Canvas dimensions and RGBA pixel,
rejects malformed and oversized buffers, and records bounded frame counts and ages in
`desktop-ui-results.json`. Xvfb checks correctness only; it is not a performance benchmark.
The Desktop smoke also connects a fresh profile to a separate store-only loopback node.
It waits for the connection and the real search result, then checks that search is unavailable,
Retry is offered, and the empty-results panel and network-provided filters stay hidden.
The native desktop smoke with a loopback node waits for a persisted proof cursor, kills the
desktop process, and relaunches the same identity twice. It checks that the reviewed draft
publishes as version 1 and compares the node's signed readback with the saved profile after
both launches.
The shared Linux/Windows desktop smoke blocks a known Peer ID in Settings, checks that Retry
reports the token revocation state, then unblocks it and checks that the list clears. The native
search and Liked you blocking flow remains for later UI coverage. A second identity joins the
same loopback node, and each step below relaunches its client, so state read back survived a
restart: the first identity's Like appears in the second's Liked you only and leaves with Unlike;
a pass takes a liker out of Liked you and search until Settings undoes it; a text sent after two
likes made a match reaches the other client;
the first text arrives as a request and a second one is refused until the reply opens the chat;
an edit and a delete reach the peer; Clear removes only the local history and the chat stays
writable; Block hides the chat, refuses local send and history, and the blocked peer's next text
is not stored even after Unblock. The shared Linux/Windows
desktop smoke measures the Peer ID text at narrow and
wide layout widths: it must wrap when space is tight and return to one line
when space grows, without changing the identifier. Its final check also runs the short Peer ID
rule on fixed IDs: "@" and the last 6 characters, one more for each tail another known ID shares,
and a copy of the same ID in another slot counts as no collision. On first identity creation, desktop smoke
also opens Settings to verify the active identity's full Peer ID, its short form and key backend,
creates another identity there,
switches between both identities, verifies that a changed privacy toggle stays with its own
identity, checks that Cancel receives focus in the removal dialog, cancels removal once, then
confirms removal and relaunches to
verify the surviving identity and Settings inventory. In the add-identity case, it also pauses an
old identity response, shows the newer picker, resumes the old response, and checks the picker
remains visible before returning to Ready. A late failure leaves the picker alone too, and a
current failure shows the storage error with Retry, which reopens the kept identity. It then
pauses old Search and Chats requests, starts current requests after returning to Ready, and
checks that late old results cannot change current status or busy controls. A Chats refresh after a background pass that is paused
across an identity change does not render its rows. The two-client scenario waits for a runtime
catch-up pass with Chats closed and checks that the mail reached the local history. The Chats smoke also renders local request and conversation
rows through mocked commands while the node is unavailable. A failed mailbox check keeps those
rows and shows the localized retry message without exposing the internal error. The smoke marks
request rows until a reply, opens history and marks incoming text read locally, and checks Back
returns to the list. Mocked
send checks the reply transition,
disabled composer for an unanswered request, retention of an unstaged draft on failure, and a
locally staged text shown as pending after node failure. Refusal fixtures cover `notConnected`,
`peerUnavailable`, `ownUnpublished`, `unpublished`, `deviceUnlisted`, `checkClock` and an unknown
storage string. Known codes produce distinct safe localized text, while the unknown case stays
generic and exposes no path. Every refusal retains the draft, uses `role=alert` and the error class;
queued restores `role=status` and removes that class. The recovery regression opens the existing
review, dispatches the publication event and requires the same draft and peer to return without an
automatic retry. A newer draft prevents replacement, and an identity switch clears pending
recovery. The isolated `chat-unpublished` two-client journey starts an unpublished owner and a
published peer on the named loopback, proves an empty history after refusal, confirms publication
with both consents and restores the first text. One manual retry must produce one staged request;
`chat-reply` proves its arrival, and a second unanswered text is refused without another history
item. The runner lives in `desktop_smoke_unpublished.py` to keep the existing smoke files bounded.
The Rust preflight test requires own draft0 to fail as `ownUnpublished` before network admission.
A fresh Profile visibly says Not published.
The Found profile smoke opens a
`none` chat, sends one first text and checks the pending request row and disabled second send.
Late history and send results are ignored after an identity switch. The Clear chat smoke checks Cancel, a failed clear,
confirmation with an empty row and local-only note, and a late result after switching identity.
The Block smoke covers request/open controls, a failed local block, pending network revocation,
immediate row hiding and an old result after identity switch. Android delivery markers are checked by semantics at font scales 1x and 2x: all four tags expose
their full localized `contentDescription`, live delivery/read updates replace the current marker,
deviceReceived does not reuse the read double-check, and incoming/edited/deleted read states are refused.
Android grouping regressions cover exact 15-minute, author, out-of-order, local-day and null-time boundaries;
stable unique keys across text/photo/sticker rows; localized day and short-time output without the former full
date-time; and automatic scrolling to message 60 within one long group. iOS delivery regressions use a
six-message fixture for all four states plus edited/read and deleted/read negative controls. XCUI checks exact
English/Russian accessibility labels at normal and AccessibilityM text sizes; unit tests cover default-off,
edited/deleted suppression and distinct labels. iOS grouping unit tests cover exact 15-minute, author,
out-of-order, UTC day and null-time boundaries, stable unique text/photo/sticker IDs, short-time versus full
date-time and the 60-message latest-row target. The delivery XCUI matrix also reveals a nonempty day separator
at each language/Dynamic Type size. The message-menu chrome checks one
named More per applicable message, no former direct action toolbar, first/arrow keyboard focus,
Escape/outside/area dismissal and right-click. A nonempty text selection retains the native context
menu; action fixtures still verify the exact original message targets. The grouping smoke builds
14/16-minute, author-change, local-midnight and pending-time cases. It requires one group per
boundary, localized separators, one incoming author label, no repeated You, short visible time with
exact `dateTime`, and the original Edit target. The Edit smoke checks the action
only on live own text, current text in the editor, Cancel, refreshed text and edited mark,
retained unstaged draft, pending delivery for a staged edit and a late identity result. Refused
send/edit/delete fixtures deliberately expose a concurrent own message, identical edited text or
terminal tombstone in history: those cannot acknowledge the rejected operation. Committed fixtures
return explicit `{ id, queued }` outcomes, and late edit/delete results use the same IPC shape. The
Delete smoke checks the best-effort warning, Cancel, own-message placeholder, retained text on
an unstaged error, pending delivery after staging and a stale identity result. The delivery
smoke renders only own status, refreshes node acceptance after a catch-up pass with no new text,
and checks all marker states by localized accessible name and SVG geometry: pending has a clock,
deviceReceived has a device rather than the read double-check, and read has two check paths. Every
marker is keyboard-focusable with pointer/focus explanation. It checks device-received after
reopening and that a pass failed after commit still shows the committed row once. The read smoke
checks that Read replaces the delivery marker
on the covered text only, that a hidden window neither marks read nor sends a receipt, and that
returning to the window does both; the two-client steps check a receipt sent after turning the
setting on, its mark after a restart and silence at the default. The presence smoke checks the
mark in the row and the open chat, that a pass with no new mail removes it from both, that focus
sends presence and that a hidden window does not; the two-client steps make a match, check the
hourly throttle and wait for the mark on the other client. A later pair of steps sends 102 texts
to the stopped client across four runs with a 60-second budget to start sends in each. When a
send queues a write, the test waits for its acceptance before starting another message. It verifies
all 102 texts in the sender's history and requires node acceptance or a device receipt for each
before starting the recipient. Mail passes retry queued writes without drafting duplicates. Sender and recipient each
refresh the deadline when more texts reach the required state. A sender timeout lists missing
rows separately from recorded delivery states and reports the last mail pass outcome. Store
tests cover
persistence
across restart
and ignore receipts for a superseded message generation. The forwarded-text smoke checks a
localized Forwarded label in the list and history, keeps the verified MLS sender as author,
and leaves ordinary text unmarked; the Linux smoke runs in English and Russian. Rust tests cover
source group/author/ID and deleted-state checks before the desktop forward command can send. The
Forward action smoke checks target filtering, Cancel, an unstaged error, queued delivery of an
edited source, no second submission after a queued result, and a
late result after switching identity. The link-host smoke checks IDN punycode, a `user@host`
spoof and absence of clickable links or previews in a message request.
The shipped page loads `chat-photos.js` before `chats-ui.js`, after Search's helpers;
`chat-message.js` then uses the controller's helper references. The smoke runs after these
classic scripts have established their shared page scope.
The chat photo smoke sends a JPEG with an added EXIF segment and checks that neither the photo nor
the preview given to `send_chat_photo` holds it, then checks the full, offline and unsupported
states and that a request offers no Attach photo.
The native desktop draft-photo journey samples rendered pixels after adding a PNG and an asymmetric
EXIF-rotated JPEG and after reopening Profile. The two JPEG color bands distinguish a correctly
rotated preview from an unrotated or blank tile. Reorder and removal leave the oriented JPEG as the
saved fixture. After restart, the journey checks both the canvas backing store and native WebView
frame after Search, Chats and Settings round trips. It also proves that the photo hashes/revision
and an unsaved About edit survive navigation. Linux samples the native frame at 440 and 1280 px;
other desktop platforms retain the backing-store checks because native capture is Linux-only. The
sidebar own avatar is sampled after Search → Profile and native window hide/restore as well.
The same case reopens a peer card and checks that old
likes and block responses cannot change the new card or its controls. It also delays the old
safety panel, camera capture and sensitive copy across a switch; an already active camera stream
stops synchronously when the switch begins. The safety-number smoke waits for the confirmation
dialog's close event before reopening it. It reports separate failure deadlines for capture,
confirmation, camera completion and clipboard operations. The old copy still schedules
its expiry. Paused profile load, place-name lookup and save results cannot repaint the newer
editor. An old Save or Publish preview cannot unlock the newer form or open its dialog; old
publish and hide results cannot change the newer progress, dialog or busy controls. It checks
that an old profile search-wait timer, search-send response and elapsed timer do not affect the
new editor. Late usage and status responses cannot repaint the new storage card or status bar,
or rearm old polling. It pauses privacy loads and saves across identity changes and checks that
old success or error responses cannot change the new toggles or error state. Paused blocked-peer
loads, unblock and revocation callbacks cannot change the new list, status or controls. An old
Settings identity inventory response cannot replace newer rows or show an old error. Paused node
status, settings load and save responses cannot change the new node form or unlock its Save.
A late tray result cannot replace the new window controls. Old removal inventory and profile
responses cannot open a dialog after a switch. An old withdrawal cannot remove the new identity
or change its dialog to Offline; a current withdrawal still proceeds. An old launch network
load cannot start a dial or repaint the newer connection status; a late old dial cannot repaint
it either. The shared sidebar regression also rejects configured-name exposure in text, tooltip
and accessibility, reads visible state from its dedicated label, derives the accessible name from
avatar fallback letters and localized state,
requires a stacked, halo-separated status dot 1–4 px above and left of the avatar and a centered profile name without an avatar-sibling overlap; the negative control rejects the old zero-offset unstacked dot,
and checks the keyboard-accessible Network editor shortcut at normal and narrow widths. The editor is the last card
in Profile after technical metadata, while Settings has seven other categories and no Network entry.
Old active or draft
network file loads and a late draft-save error cannot change the
new network form or status. A late old check cannot update the new rows or start activation;
late activation cannot apply the node, and old error/finally cannot change the new status or
busy controls. Paused clipboard success and failure cannot alter the next identity's Peer ID,
copy label or selection; an old label reset timer is ignored. A late place suggestion for the
same text cannot replace the newer identity's suggestion ID or validity. That relaunch checks
the Storage card:
the own-profile Peer ID and applicable file-key backup follow the editor and primary actions in
DOM order, with the old first-metadata layout failing the same readiness check. The message store
path sits in the shown identity folder and has a size, no size reads as a zero,
free space shows, and the node row shows on Linux and is hidden on Windows. Each visible storage
path is one text node with its original characters. The native identifier tests also select
the storage path markup and measure wrap across distinct rendered rows at narrow width, using
spaces and Windows separators. A legacy grouped path verifies that the check rejects grouping.
The status bar then shows no traffic before any network, shows the message store size, and wraps
without overflow at the 400 px minimum window width.
The window cases move the window, quit with Ctrl+Q, check `window.json`, relaunch to the same
bounds, then relaunch with an off-screen saved position and expect the window centred on the
primary display. The single-instance case hides the window and launches the app again: the second
launch must exit and the hidden window must come back.
On Linux, WebKitGTK keeps the native text-selection menu actions. The Russian highlight-link
label uses compact wording to fit the original GTK popup allocation. The English and Russian
native smoke waits for a painted frame, verifies that the highlight-link label fits
inside both the popup and monitor, checks a clipped boundary as a negative control and compares
the result of the native Copy action to the original selection.
On Linux the tray cases run `fake-tray.py`, a StatusNotifierItem host on the session bus that clicks
the tray menu by position: without a host the tray settings are off; the host's Quit exits the app;
close-to-tray hides the window until the host's Open, and `tray.json` keeps the setting across a
relaunch. In the host-loss case, the fake host acknowledges registration calls, keeps its registry
empty, and exits on the hidden-window marker. The app must restore the window after the D-Bus host
disappears.
The two-client steps run `fake-notify.py`, a notification server on the session bus, on Linux: with
the window hidden and the Name and text setting on, a real mail pass must send a notice with the
escaped text, and only the server's click on it brings the window back. The summary's name is
not checked, because after a restart the sender's profile may not be in memory yet.
On Windows `windows-tray.py` opens the notification-area menu through tray-icon's hidden window
and picks Open or Quit by index; it runs the quit, close and relaunch cases, since the
notification area is always there. Before Quit it checks that the window has its small icon; the
large taskbar icon is the executable's. Before the smoke, `check-windows-icon.py` compares the 16,
32 and 256 px images of the executable's icon group with `clients/windows/icons/icon.ico`: on the
debug build in CI and on the `dyapp.exe` unpacked from the portable ZIP in the release and nightly
size workflows.
The English, Russian and pseudo-language runs check Settings actions, the active identity's
localized storage kind, and the failed network status in the selected catalogue.
It also checks that a profile with no selected fields previews an unknown age, no full-date warning,
and unchecked 18+ and public-data confirmations. It rejects publish without the public-data
acknowledgement and checks that editing clears both confirmations. A separate save/restart pair
checks a nonempty draft and its public preview. On Linux, another case uses a loopback `dyappd`
node to publish the reviewed fields with both confirmations, waits for the verified version,
then compares the node's signed profile payload with the locally saved draft and checks that the
post-publish UI readback fields, age range and full-date warning equal the reviewed preview. The
same Linux
fixture first attempts publication without an active network, checks that the draft survives,
and that search asks to connect with a retry. The disconnected Chats visit must also show a
mailbox refresh error instead of claiming the empty Liked you list is current. It then checks the node under a wrong pin, under
another network name and a closed port, each with Continue disabled and no active network; the
next launch retries, connects and retries the publication. A fresh first run connects to the same node on the
wizard's network step and must leave an active network. After it,
a search on the node shows an empty sample because the only published profile is the active identity,
which the adapter excludes, with the node's filters and no
failures; it must offer the place filter, and Germany with Berlin picked from the suggestions
finds nobody, since the published profile has no place. The smoke then publishes a second,
independent client identity with one real photo to the same node, which runs the media role, and
reads back both signed profiles; this prepares an actual peer for the interaction scenario. The
first client then finds it in search and sees the thumbnail and the full image. After activation, a node case turns on the app's own node in Settings: the form shows
its defaults, refuses a 3 MB disk limit, shows the running node ID, then stops it, and the script
checks the saved `node.json` is off. The desktop test then leaves the Network area for
Profile and comes back, checks that draft rows and failed row statuses survive navigation, and compares
the active network file byte for byte before and after a failed check. A deterministic
Rust unit test cancels and resumes a 30-bit puzzle; the UI smoke does not race the ordinary
11-bit puzzle.
Without a node, both platforms check the empty list, a closed port next to an invalid row that
activates nothing and shows the rows in the error details, a relaunch that shows Offline and
keeps the draft unactivated, navigation that keeps the draft and failed rows, and Cancel on a seed
that accepts but never answers. dyappd builds only for Linux, so on Windows the connected
(Connected again at the next launch, kept by a Cancel), wrong-pin, wrong-network and
wizard-connect and device-link paths are an accepted gap: they run the same `clients/desktop` code and are verified on Linux only. There a second client on its own D-Bus session, which keeps the single-instance check out, links to a published identity through the node, in each language and the pseudo-locale: both list two devices, a disconnect wipes the new client, and no slot stays on disk. The same
holds for publishing, searching on a node and the node settings. Without dyappd, the smoke
instead runs the no-network start of the Linux fixture on a fresh identity: publishing keeps the
draft and offers the network, and search asks to connect.

| Platform | Where it runs | Unit | UI | Result check |
|----------|---------------|------|----|--------------|
| Android | Docker (local + CI) | 24 JUnit files (`app/src/test/.../`, including birth-part and network-result checks) | 41 instrumented (`AppUITests.kt` ×5, `IdentitySettingsTests.kt` ×3, `AppearanceTests.kt` ×2, `SearchTests.kt` ×4, `ProfileDraftTests.kt` ×4, `ProfilePublishTests.kt` ×5, `NetworkDraftTests.kt` ×2, `AppLockUITests.kt` ×3, `LockSetupTests.kt` ×7, `WizardIdentityTests.kt` ×2, `PseudoLocaleTests.kt` ×3, `ActivityLifecycleTests.kt` ×1) | `check-junit-results.py`, `check-instrumentation-results.py` (≥3) |
| Linux | Docker (local + CI) | Cargo tests for shell, slots, key stores, network settings, media/stickers and bundled frontend | Shared `desktop-smoke.py` under Xvfb and GNOME Keyring; node/tray availability selects additional cases, including real sticker import/restart in full-flow mode | `run-cargo-unit-binaries.py`, `desktop-smoke.py` |
| Windows | CI only (windows-2022) | Shared desktop Cargo tests, credential backend, bundled frontend and focused bootstrap free-space/quota tests | Shared native smoke with platform-specific tray checks and real sticker import/restart; exact counts come from each run report | same |
| iOS | CI only (macos-15) | Swift unit files in `clients/ios/Tests/`, including Keychain and network draft cases | XCUITest in `clients/ios/UITests/` | `check-apple-results.py` (≥3) |
| macOS | CI only (macos-15) | Shared desktop Cargo tests, including login Keychain | Shared in-process desktop smoke in a Tauri `.app` | `desktop-ui-results.json` |

**Empty or skipped is failure.** Every checker rejects a missing report, zero tests, any skipped
test and any failure: `check-junit-results.py` (JUnit XML), `run-cargo-unit-binaries.py` (empty
`--list` per binary), `check-instrumentation-results.py` (needs `OK (n tests)` with n ≥ 3 and
`INSTRUMENTATION_CODE: -1`, because `am instrument` exits 0 on failures), `check-apple-results.py`
(xcresult summary: ≥3 total, 0 failed, 0 skipped, result `Passed`). The iOS Search shard
also requires the named `SearchUITests` scenarios declared in that verifier to
appear as passing test cases in `tests.json`. A test that passes only on a
retry is [flaky](README.md#flaky-tests): `xcodebuild test` retries a failed test up to twice
(`-retry-tests-on-failure -test-iterations 3`, each try limited to 10 minutes by
`-default-test-execution-time-allowance`, so a wedged test fails instead of using up the suite's
60 minutes) and `check-flaky.py` reads the
`xcresulttool get test-results tests` tree. The iOS profile-share UI test attaches native PNG files
and viewport/element frames for the empty list, eligible target and sent confirmation to its
xcresult. The English and Russian scenarios request Accessibility Medium text and record the
actual SwiftUI category at each capture. The empty-list hint wraps at the current width
and keeps its full text height in both languages.
The fixture-enabled run also captures sending and failure. Its first submission waits for the
test to reject it locally by tapping the sending status, then the retry uses the real peer
and verifies receipt.
Native CI exports these attachments to `ios-screen-evidence-chats`. For each locale, look up the
semantic attachment names in `en/manifest.json` or `ru/manifest.json`. The root
`provenance.json` records the source commit, simulator destination, executable SHA-256 and
hashes of the named PNG and geometry files. Confirm the source commit before reviewing the screenshots.
The same artifact includes sticker media expiry, waiting for the pack, saved confirmation,
picker and manager in English and Russian. Each screenshot records current geometry and the
actual Accessibility Medium category from its visible sticker control. The same journey captures
`chat-incoming-request` in both locales after the received message and request notice appear.
It captures `chat-composer-draft` after the reply appears in the field and Send is enabled.
The same test records `chat-reply-edited` and `chat-reply-deleted` after the thread shows the
edited reply and the deletion marker, respectively. After committing the edit, the test waits
for the chat header button and the conversation row in sequence, then waits for the keyboard
to disappear before capturing the edited reply.
The receipt records the input, Send and keyboard frames and verifies the keyboard leaves both
composer controls visible. The incoming request notice keeps its full height so the reply
instruction can wrap above the composer.

Android's `am instrument` has no retries, so CI reruns up to twice, each time only the tests
the failed run lists (`-e class`, checked
with a minimum of one test), or the whole suite when it lists none. The tests listed by a
failed run before a passing one are flaky (`android instrumentation` when a failed run lists
none). The main suite and explicit peer/photo phase invocations use
`android_instrumentation.py` with raw status callbacks (`am instrument -w -r`). Startup, each
completed named test and final ADB exit have fresh failure budgets (normally 300 seconds, 900 for
the main suite and long worker phases). The monitor has no aggregate suite timer; the CI lane still
has a separate outer command budget of 37 minutes for the primary lane. Only matched
start/completion records advance progress,
including failed or skipped test outcomes; logs, repeated statuses and partial lines do not.
Each monitored invocation flushes validated start/completion events with exact test identity,
completed count, outcome code, monotonic elapsed seconds and a Unix timestamp into its matching `.progress.jsonl`
sidecar. Appending `runner_started`/`runner_finished` markers separates invocations and retains
completed JUnit retry attempts. An outer deadline can stop a healthy long suite too: compare its
last exact completion/start timings before diagnosing a stalled test. Timing events never establish
a passing suite or relax the existing failure deadlines.
The final JUnit checker rejects raw ignored/assumption statuses (-3/-4), even with an `OK`
summary, and writes a success JSON only after all gates pass. The ordinary suite excludes the
three phase-only permission/retained/worker classes and only the forged-search method using
`notClass`; their separate argument-bearing invocations remain required. This avoids intentional
assumption skips without removing ordinary Search tests. A stalled invocation exits 124;
an ADB exit without a final runner result exits 125. These and other host-command errors stop
the suite without a possibly overlapping retry; the original report is retained.
The desktop smoke runs one app
instance per case: system create/restart, then in that profile add a file identity, restart past a
pending slot left by a simulated crash, pick from the picker after `active-profile` is
corrupted, reopen it and remove it through the remove screen; add another file identity, show
recovery after its key is corrupted and again after it is deleted (Details start collapsed,
Copy copies the code and slot row) and remove it from recovery (each removal must delete only
its slot folder and reopen the system identity); file create/restart, then
reopen the same key moved to the pre-slot root layout; a profile draft create/save/restart pair,
which rejects an unlisted place, checks that unsaved fields and its invalid state survive
section navigation, picks Berlin from the suggestions, checks it after the restart and clears it
with the country;
then Russian, pseudo-locale and an
injected rejection that hides the Profile heading. The restart in
each mode must report the same 64-character Peer ID. Full-flow desktop smoke additionally runs
`sticker-import` and a separate-process `sticker-restart` for both storage modes. A real
File/DataTransfer/change event carries a small valid TAR to the actual import command; empty
and oversized selections must not invoke it. The oversized file derives its size from native
`maxArchiveBytes`, rather than copying the parser limit. Controlled controller tests cover missing,
invalid and pending metadata, advertised/actual size drift and the exact supplied boundary;
only the boundary case reaches scripted native validation. The test intercepts only the OS chooser's default
click, so it does not automate the chooser window. Native list/page readback checks owner,
manifest and bounded RGBA before and after restart, with EN/RU import/restart captures.
Readback follows the first page's cursor to verify the final sticker and end of pagination.
A Rust test closes admission with an import lease held, then verifies the import commits to
the original slot and is absent from the successor's collection. A
late old-input change after reopening must not import into the new manager. Locally prepared
WebKit tests exercise these browser events with mocked IPC; only native CI proves the backend
and process-restart path. Successful runs print
`UI_SMOKE_PASS:<peer-id>` (empty for the recovery case) and exit 0; failures print
`UI_SMOKE_FAIL:` with the failed UI check or error before exiting 1.
The desktop profile unit test also saves an entirely unspecified draft, reloads it, and advances
the publish puzzle after an explicit 18+ attestation; gender and every other field remain optional.
The Debian client package smoke installs and unlocks GNOME Keyring inside a
fresh D-Bus/Xvfb session and distinct test user for each binary (installed DEB
and tarball). Both binaries run the full system and file storage checks. A
separate home is needed because GNOME Keyring persists the first binary's
`primary` identity across D-Bus sessions. Without a running Secret Service the
application correctly disables that choice, making the system-mode smoke fail
rather than silently falling back to file storage.
Before each ordinary Linux case, the CI-owned provider (`DYAPP_TEST_SECRET_SERVICE=1`) must report
an explicit unlocked collection. After a property-read failure, a D-Bus ownership check
distinguishes an absent service from an unknown state. The runner starts the provider once
when D-Bus confirms no owner, or replaces it once when the collection reports locked.
Either recovery waits for D-Bus registration with a deadline, then requires an unlocked
readback. Failed ownership checks and malformed property
replies stop the case. The runner probes only sessions explicitly marked as CI-owned.

On Linux, `linux-test.sh` keeps Xvfb server stderr in the shared check log instead of
letting `xvfb-run` discard it. When the desktop smoke fails or times out, it adds up to
4 KiB of display/session state before `xvfb-run` cleans up: the local display number,
X11 socket presence, up to eight Xvfb PIDs with their process states, and whether Xauthority
and D-Bus session settings exist. It does not dump the environment, cookie contents or
session addresses. An absent process is evidence of absence at capture time, not a root
cause diagnosis. Startup failures before the smoke starts retain Xvfb stderr and their
nonzero exit status; a display failure without `UI_SMOKE_FAIL` still fails the negative
case. There are no added retries. Successful runs keep the usual single `OK` line.
The shared runner retains raw logs and bounds displayed diagnostics as described in
[Docker check output](docker.md#using-the-helper-script); native CI uploads them as
`linux-check-output`, while local Docker output identifies its retained log path.

### Localized strings

Practice D1. Every visible string of the shells lives in a catalogue, and the UI tests also run
on a pseudo-locale:

| Shell | Catalogue | Pseudo-locale test |
|-------|-----------|--------------------|
| Android | `res/values/strings.xml` and `res/values-ru/strings.xml`, read with `stringResource`; plurals go in `<plurals>` | `pseudoLocalesEnabled` in the debug build; `PseudoLocaleTests` renders the start screen with an en-XA context and expects its accented strings, and renders the start screen and Settings in Russian |
| iOS | `clients/ios/DYApp/Localizable.xcstrings` (String Catalog); `Text("key")` looks the key up, plurals are catalogue variations | `testDoubleLengthPseudoLanguage` launches with `-NSDoubleLocalizedStrings YES` and expects the doubled, hittable ready text |
| Linux, Windows | `clients/desktop/ui/i18n/{en,ru}.json`; `app.js` fills each `data-i18n` element, plurals use `Intl.PluralRules` | `--pseudo-locale`: `app.js` accents every string and pads it by 40%, the smoke expects `[Réádý··]` |

The tests compare against the selected catalogue (Android, desktop) or expected language text (Apple).
`check-repository.py` fails on a Compose `Text("…")` literal under `clients/android/app/src/main`, on a
SwiftUI `Text("key")` whose key is not in the String Catalog, and on visible text in
`clients/desktop/ui/*.html` outside `<script>`/`<style>` or a `data-i18n` key missing from `en.json`.
Strings that are data, such as the peer ID, are not catalogued. English and Russian are
shipped for v0.0.1. Android and Apple use the OS app locale; desktop selects `ru.json` when
the primary browser locale is Russian and `en.json` otherwise. The repository quality check
requires every English catalogue key to have a nonempty Russian value. The Linux/Windows smoke,
Android instrumentation and Apple UI suites each exercise the Russian ready screen. The Linux
application menu entry also has a Russian description.

### Lowered proofs of work

The full profile proof of 11 bits took from 5 s to over 3 minutes on the iOS runner, about 12
nonces a second, and a slow one failed chat tests on their readback wait. So the UI suites of every
client lower it to 4 bits, a second or two, while still running the real proof. Both ends must agree:
the test node gets `DYAPPD_SEARCH_MIN_PROFILE_POW_BITS=4`, and a client gets
`set_test_profile_pow_bits(4)` from its test code (Android), its `--ui-test-slot-root` launch (iOS), or `--ui-test` with `DYAPP_TEST_CONFIG_DIR` (desktop).
The iOS slot-root and Ready-screen failure fixtures are compiled into Debug builds only.
The Apple release producer rejects
an iOS executable containing UI-test launch arguments before packaging the IPA. Clients do not read the node's hint for this
value yet, so the node setting alone changes nothing. The value also sets the minimum a search accepts, so
a test process that reads a lowered profile needs it as well. Production clients and nodes keep 11.

## Local Docker suites (Android, Linux)

Requires Docker with Compose. All commands run from the repository root.

```bash
bash tests/scripts/ui-test.sh prepare           # build images (online; also run by make prepare)
bash tests/scripts/ui-test.sh android           # = make ui-test-android
bash tests/scripts/ui-test.sh android-emulator  # = make ui-test-android-emulator
bash tests/scripts/ui-test.sh android-permissions # API 37 LAN grant/revoke phases
bash tests/scripts/ui-test.sh linux             # = make ui-test-linux
bash tests/scripts/ui-test.sh prototype         # = make ui-prototype; desktop prototype screenshots
bash tests/scripts/ui-test.sh prototype-android # = make ui-prototype-android; Android prototype screenshots
bash tests/scripts/ui-test.sh all               # Android unit, API 31, API 37, Linux
bash tests/scripts/ui-test.sh shell [android|linux]   # = make ui-test-shell (android)
```

`all` ends with "Local Docker UI inventory passed; Apple/Windows native CI is required
separately" — it does not cover iOS, macOS or Windows. There are no `ui-test-all` or
`ui-test-linux-gui` targets and no X11-forwarded GUI mode.

Images build only at `prepare`; `run` uses `--pull never`, and test containers run with no network
(the emulator pair uses an internal network; `android-build` is online to fetch dependencies),
read-only root, `cap_drop: ALL`, the host user's UID/GID (`DYAPP_UID`/`DYAPP_GID`), and
`check-container-isolation.sh` runs first.

### Android

- **Image** `dyapp:android-tools` (the `android-tools` stage of
  `tests/docker/Dockerfile.android-test`): Debian bookworm, JDK 17,
  Android cmdline-tools (checksum-pinned), SDK platform 37.0, build-tools 36.0.0, NDK,
  system image `android-31;default;x86_64` (Android 12, the supported floor), Rust 1.99.0 with the
  Android targets and `cargo-ndk`. It holds no source: every Android service mounts the checkout
  read-only at `/app` and `build/android-build` at `/app/build`, so a source change needs no
  image build.
- **`android-build`** (`android-test-in-container.sh build`, run first by `android`,
  `android-emulator`, `android-permissions` and `all`): copies the sources to `/tmp` with `build/` linked to
  `/app/build`, checks the wrapper jar checksum and builds the real Gradle project
  `clients/android/` (its own `gradlew`; Gradle 9.8.0 distribution checksum-verified; AGP 9.4.1
  with built-in Kotlin and the Compose compiler plugin 2.4.20): `:app:assembleDebug`,
  `:app:assembleDebugAndroidTest` and `:app:compileDebugUnitTestKotlin` with the debug core for
  x86_64 only, then a host `build/debug/dyappd`. The Gradle home (`gradle-home`), cargo home
  (`cargo-home`) and outputs stay in `build/android-build`, so a second run is incremental.
- **`android`** → service `android-unit-test` → `android-test-in-container.sh unit`: offline
  `./gradlew --rerun-tasks :app:testDebugUnitTest` on a copy of the project with the prebuilt
  core, then `check-junit-results.py`.
- **`android-emulator`** → service `android-emulator-test`, which `depends_on` service
  `android-emulator` being healthy:
  - `android-emulator` creates the AVD in `build/android-avd` (the emulator wants ~7.4G free
    for its 6G minimum userdata partition, more than the RAM `/tmp` has) and starts the emulator headless with `-accel off` by default
    (software emulation: **no KVM needed**, but slow). With `DYAPP_KVM=1`, `ui-test.sh` adds `tests/docker/compose.kvm.yml`, which passes `/dev/kvm`, adds the container user to the group that owns it on the host (`DYAPP_KVM_GID`, taken from `stat -c %g /dev/kvm`) and sets `-accel on`; locally that is `DYAPP_KVM=1 make ui-test-android-emulator`. CI also opens `/dev/kvm` with a udev rule. Health check: `sys.boot_completed = 1` and
    the package manager responds, polled every 15 s for up to 120 retries.
    Before the emulator, it generates a 22-bit production-proof key and starts that `dyappd` with the
    `store`, `search` and `media` roles (a publish uploads the draft's photos) on `127.0.0.1:33445`, advertised as `10.0.2.2:33445`, the guest's address for the container's
    loopback; its storage and logs go to `node/` in `build/android-reports`. After the suite,
    `forge-search-index.py` flips the signature of every indexed record there, and
    `SearchTests#forgedResultsAreDroppedAndListed` runs alone with `-e forged 1` (otherwise
    skipped): the search must list no profile and show the invalid-reply failure.
    Before that mutation, `SearchPaginationTests` uses a separate loopback provider. A FIFO
    reports its bound port and public test IDs before instrumentation starts. The test edits the
    age filter after page one, loads the next page, and checks the updated and new verified
    profiles, the invalid-record diagnostic, and the exhausted continuation. It runs once and
    writes its instrumentation output to `search-pages.txt`.
    The primary first attempt additionally derives expected `class#method` identities from Kotlin
    `@Test` declarations, excluding `@Ignore` and the finite `notClass` inventory above. A declared
    test missing from the report fails even when the summary count is green. Selective retries and
    separately named phases do not use the source-set check.
  - `android-emulator-test` (`ui`) installs the prebuilt debug and androidTest APKs, disables the
    on-screen keyboard (its opening moves the layout under a tap that follows typed text), runs
    `am instrument -w com.dyapp.test/androidx.test.runner.AndroidJUnitRunner`, validates the
    output, and pulls the app's `files/ui-ready.png` screenshot (must be non-empty). On failure it
    also captures `failure.png` and `window.txt`; `logcat.txt` is always captured.
  - CI runs the primary instrumentation, legacy permissions and forged search in `android-emulator`
    and the retained-peer, worker reboot/upgrade and incoming PNG scenarios in `android-lifecycle`.
    Both start fresh emulators using the same prebuilt runtime artifact and keep their own reports.
    The primary command has 37 minutes because the main instrumentation can take 30 minutes before
    legacy permissions and forged search run. The lifecycle command has 30 minutes. The local
    `android-emulator` command still runs both phases.
  - The emulator container is started as a dependency; `docker-local.py` runs
    `docker compose stop` when the test run ends, so it is stopped but not removed.
  - Manual launcher check (e.g. the app icon): start the emulator alone with
    `DYAPP_KVM_GID=$(stat -c %g /dev/kvm) docker compose -p dyapp -f tests/docker/compose.ui.yml -f tests/docker/compose.kvm.yml --profile all up -d --wait android-emulator`.
    The debug APK is `build/android-build/android/app/outputs/apk/debug/app-debug.apk`
    on the host; the emulator container's root is read-only, so stream the
    APK in with `adb -s emulator-5554 exec-in 'cat > /data/local/tmp/app.apk' < app-debug.apk`
    (via `docker exec -i`) and `adb shell pm install`. On the 320x640 screen,
    `input keyevent KEYCODE_HOME` then `input swipe 160 480 160 60 500` opens the app drawer;
    `adb exec-out screencap -p > drawer.png` saves it. The system image has no icon-shape
    overlays, so only the default rounded-square mask can be seen.
- **`android-permissions`** → service `android-permission-test`, depending on a healthy
  `android-permission-emulator`: installs the same base debug and instrumentation APKs, then runs
  the explicit modern LAN phases. The emulator uses
  `system-images;android-37.0;google_apis_ps16k;x86_64`; its toolchain stage adds only that image.
  KVM and boot/package-manager readiness follow the API 31 lane, but its node key keeps the
  default 8-bit proof because no fresh-process worker runs here. Its AVD is
  `build/android-permission-avd`; node data, phase reports and logcat are in
  `build/android-permission-reports`, uploaded in `android-permission-check-output`.
  Locally `docker-local.py` stops dependencies after each suite, so the two emulator lanes run
  sequentially. CI publishes the APKs and `dyappd` from one 45-minute build/unit job, then runs the
  emulator jobs in parallel on separate runners with `fail-fast: false`. The primary job has 55
  minutes for setup, tests and report upload. The lifecycle and permissions jobs each have 45.
  Their test budgets are 37 minutes for API 31 primary, 30 minutes for API 31 lifecycle and 15
  minutes for API 37.
  The lanes retain host processes, container
  state/processes and one-off Compose logs on a stall; the main lane keeps the
  `android-check-output` artifact name.

### Linux

- **Image** `dyapp:linux-test` (`tests/docker/Dockerfile.linux-test`): Debian bookworm with GTK 3 /
  WebKit2GTK 4.1 dev libraries, Xvfb, D-Bus, GNOME Keyring and Rust 1.99.0 from a digest-pinned
  image, and the crates fetched at image build time. The image holds no build output: the
  container runs as the host user (`DYAPP_UID`/`DYAPP_GID`, set by `docker-local.py`), mounts
  the checkout read-only at `/app` and builds into `build/linux` at `/app/build`, without network. `ui-test.sh` never builds images; only a changed
  Dockerfile or `Cargo.lock` needs `make prepare` (or `bash tests/scripts/ui-test.sh prepare`).
- **`linux`** → `linux-test.sh`, after the container isolation check. With `--features ui-smoke`, it builds the app,
  the test-binary inventory `build/unit-build.json` and `dyappd` (a no-op when current), which
  is also how CI's **native - linux** runs it.
  Under `xvfb-run` + `dbus-run-session`, it unlocks a test GNOME Keyring, runs the
  unit binaries with `run-cargo-unit-binaries.py`, then `desktop-smoke.py` launches
  `build/debug/dyapp-linux` using isolated test profiles. The network cases check an
  empty list, a refused and a malformed seed row, and that the draft survives a restart unactivated.
  The loopback cases start `build/debug/dyappd` (built by the image, or by the script when
  missing), connect the form, activate the network, publish the profile and find it as the only
  search result. A separate named-network case opens the wizard against a search node without
  a configured external address, publishes a profile and checks that Desktop offers filters and
  returns the profile. The shared smoke runs this case on Linux, macOS and Windows. An answering
  store-only node must show its missing search role in Details and Copy details. Injected discovery,
  connection and Info failures exercise the same localized controls. The fixture for the employer
  filter saves the same employer before the first publication attempt
  and its retry, so the local employer filter can exercise the indexed result during the
  search update window. Then the script flips the
  signature byte of that record in the node's search index: the next search shows no person
  and lists the forged reply. Hide from search then leaves a tombstone on the node and the
  hidden flag in the store. Relisting advances the persisted hidden draft version by one. With the node stopped, removing the identity offers Retry and Remove
  anyway and Cancel keeps it; with the node restarted the tombstone goes first and the identity is
  removed. Settings → Privacy starts at its defaults and keeps changes across a restart. This
  isolated fixture uses an 8-bit node-ID puzzle in both the node and test-mode client; production
  keeps 22 bits. The Desktop smoke loopback node also uses fixture quotas sized for the
  102-message backlog and routine mailbox traffic. The sender still waits for node acceptance
  and the receiver must see every text. The network suite checks rate limiting separately.
  The profile test saves a valid draft and checks its fields after a normal app
  restart; cancellation of the publish dialog keeps that saved draft. Unsaved crash recovery is
  outside this test and is described in the [UI state contract](../architecture/ui-state-contract.md).
  The contact safety check opens a verified search result, asserts the grouped 60-digit number
  and checks that the rendered QR canvas has a white quiet zone and black finder pattern. The
  QR payload comes from the active identity and selected contact. A Rust unit fixture renders
  that payload into grayscale pixels and checks the bounded decoder's match, reversed/foreign,
  bad-version, blank-frame and multiple-code results. The native UI test also feeds a PNG made
  from its displayed QR through image import and rejects that same-direction code; it reports a
  malformed PNG. Fake media-device responses verify camera denial, no-device
  status and cancellation of a pending capture without opening a real camera.
  After font readiness, the native smoke measures the comparison instruction against its current
  visible predecessor and the shared spacing token, both before and after a scan status appears.
  Hidden status/preview siblings must not remove that gap.
  Real Debian 12 capture and two-client scanning remain pending.
  Opening the panel leaves `view-verified` hidden, `verify-dialog` opens with Cancel focused and
  Cancel changes nothing, and the real `confirm_contact` refuses the own-profile fixture. The stale
  identity guards answer the command from the page: each error code keeps the mark off, an answer
  for an earlier identity changes nothing, a current answer shows the mark and the fresh profile,
  and a failed removal keeps it. Rust unit tests cover the write and the read of the mark; a real
  two-client confirmation remains pending.
  A fake-clock clipboard case copies the grouped number, runs the 60-second
  expiry through the native clipboard command, preserves a later different
  safety number, and leaves an ordinary Peer ID copy alone. The safety-number operations use
  the native plugin. The ordinary copy uses a WebView clipboard stub to verify the full Peer ID
  and exercise expiry invalidation without a user-permission prompt. Clipboard-history
  exclusion still needs a real desktop-session check.
  Android `SafetyClipboardTests` captures the production expiry Runnable instead of waiting: it
  checks the sensitive marker and exact 60-second delay, clears the owned clip, and preserves both
  an external clip with identical text and a newer safety copy when a stale callback runs.
- **Screenshots.** Smoke scripts live in `clients/desktop/ui-tests/`, outside the shipped
  `ui/` assets; `ui-tests/mod.rs` defines their evaluation order. The debug shell concatenates
  the registered helpers into one WebView script, with `main.js` last to dispatch named cases.
  `removal.js` covers offline withdrawal and tombstone removal; a failure reports the returned
  state and remaining identity count. The earlier files expose helpers in the same eval scope.
  `ui-test.sh linux` empties `build/ux-research/current/` (gitignored), mounts it at
  `/shots` and sets `DYAPP_UI_SHOTS`. At named checkpoints the injected smoke asks the test-only
  `ui_test_shot` command which widths are missing, resizes the window to 440 and 1280 px wide
  (1400 px high) through `ui_test_window`, which waits for native bounds. The smoke also arms a
  WebView resize listener before sampling current native/CSS geometry. A viewport change during
  that sample requires a fresh native reading; their measured insets account for window decorations
  without platform offsets. Geometry sampling and resizing get separate failure deadlines. The
  admitted CSS viewport must match the requested physical size minus those insets at current DPR;
  an expired sampling phase cannot issue a late resize. After the optional capture callback, two
  animation frames let the admitted viewport paint before the native snapshot.
  On Linux, `ui_test_shot` rechecks the window bounds, waits for the WebKit visible snapshot callback,
  and verifies the resulting PNG dimensions before retaining it. The optional post-capture callback
  can request RGBA values at current physical-pixel coordinates through `ui_test_pixels`; it uses
  the same bounds-checked WebKit snapshot and rejects points outside the frame. Without
  `DYAPP_UI_SHOTS`, or on non-Linux platforms, it returns no samples. Narrow overflow audits and window restoration
  use the same readiness. The
  Xvfb screen is 1280x1400. Files are
  `<state>-<lang>-<width>.png`; the first capture of a state wins. After the English pass,
  `linux-test.sh` runs `desktop-smoke.py` again with `DYAPP_SMOKE_RU=1` (every case gets
  `--ui-test-ru`) for the `-ru` files, so the screenshots roughly double the desktop smoke time.
  Without `DYAPP_UI_SHOTS` the command does nothing. A failed or empty screenshot fails the UI case.
Linux CI sets this variable for the EN/RU smoke runs and includes their PNG files under
`linux-smoke-shots` in the `linux-check-output` artifact. The Russian smoke report is in
`linux-smoke-shots/ru-results/desktop-ui-results.json`; the English report keeps its existing path.
The desktop file-slot smoke imports a fixture pack and reopens it. It temporarily moves the
fixture sealing key to verify that native readback refuses access and leaves the key absent,
then restores the original key and checks readback under the same identity.
The Windows smoke also exercises import and restart in Russian with a fresh file-slot profile.

The Tauri groups, group and group_members read paths validate 16-byte IDs and identity
isolation through the same bounded Store projections. The native group journey renders deterministic
list/detail fixtures at 440/1280 in English and Russian, then checks load failure and stale identity
and group responses. Ordinary members retain only Back. Owner/admin journeys exercise every typed
create/join/add/remove/ban/set-role/invite/approval command, role-aware controls, required inputs,
retained drafts and sanitized failures. Deferred writes prove duplicate clicks submit once and stale
identity/group completions cannot repaint the current view. Group history checks arrival-ordered
texts, neutral events and unread mentions from actual `stage_text` rows. The native feed journey
verifies ordered message/system rows and an unread mention. The Rust projection
regression also proves that an event serializes its numeric kind under the nested `event` object,
without a second flattened `kind` or actor field colliding with the feed-item discriminator. Typed
membership commands use fresh profiles, KeyPackages and shared outbox delivery; direct unauthorized
calls are refused. The invite URL codec roundtrips every field and rejects trailing or malformed
input without exposing prepared envelopes or WriteTokens. Pending-request regressions prove restart
persistence with a 16-byte OpenMLS group ID and select the canonical join request among older durable
outbox writes rather than assuming it is the first queued envelope.

The shared sticker smoke captures `stickers-import-confirmation` after checking that the saved
notice is visible and the initial hint is hidden.
  States: `setup`, `wizard-network`, `picker`, `ready`, `settings`, `storage`,
  `settings-storage`, `remove`, `remove-offline`, `recovery`, `recovery-details`,
  `network-empty`, `network-failure`, `network-connected`, `profile-edit`,
  `publish-dialog`, `profile-publish-failed`, `profile-published`, `profile-hidden`,
  `profile-unhidden-pending`, `search-not-connected`, `chats-not-connected`, `search-results`,
  `search-profile`, `search-safety-confirm`, `search-safety`, `search-safety-verified`,
  `search-empty`, `search-error`, `chat-new-device`, `statusbar`, `tray-none`, `tray` (where
  the test flow reaches them). The in-progress network check and the publish puzzle finish
  too quickly to capture. `wizard-network` at 440 px requires the full Peer ID card to shrink and
  wrap without horizontal overflow, preserving the 8-character chunks and exact copied text.

- **Accessibility audit.** Linux and Windows CI supply checksum-pinned axe-core 4.14.0
  through `DYAPP_AXE`; a missing, unreadable or wrong-version engine fails. Before every
  named smoke screenshot checkpoint, including runs without `DYAPP_UI_SHOTS`, the shared
  `criteria-axe.js` audit enables every WCAG 2.0–2.2 A/AA tagged rule explicitly, including
  disabled-by-default `target-size`. It runs in light and dark themes and reports every
  affected element. Contrast/target-size results requiring review also fail. At the first
  checkpoint it verifies that low-contrast text and adjacent undersized buttons are rejected.
  The existing native checks also reject positive `tabindex`, missing focus rings and
  horizontal overflow at 440 px. The iOS Profile and Settings journeys also run
  [native accessibility audits](#native-ios-accessibility-audits).

Desktop cache UI fixtures script native verdicts rather than copying cache admission policy.
They await admission before inspecting confirmations and preserve the existing cancellation,
identity and uncertain-write checks. The actual native settings smoke also refuses a decimal
that floating-point conversion would round to a whole-byte budget, checking the unchanged stored
limit and exact raw input.

Desktop private-note checks script native `invalidNote` verdicts without a copied length predicate.
An oversized Unicode draft must reach native admission unchanged, preserve the stored note and
editable raw draft on refusal, and support a corrected save and explicit clear. The actual native
Store checks retain invalid-ASCII/Unicode rejection, unchanged stored data and no outbound work.

Desktop profile-scale checks distinguish a real select with no selected option from an explicitly
selected zero-valued unset. All offered scales exercise serialization refusal; actual editor saves
also assert zero persistence calls for missing required/optional selections and preserve unrelated
fields on explicit unset. Native Store checks refuse unknown required/optional codes without
replacing the saved draft.

Desktop profile-input checks await the actual core interpretation and the field-assessment
completion promise. Held assessment failures are delivered after replacing the text and after
reopening an equal editor through real identity navigation; neither may invalidate the current
form. Publish/solve fixtures acknowledge actual invocation through their held-call signal, with
a fresh check deadline for each awaited transition.

### Desktop prototype screenshots

Run `.github/workflows/prototype-review.yml` manually from GitHub Actions for current desktop
prototype review evidence without building WebKit tooling locally. The `docker - prototypes`
job builds the existing capture image, then requires a real `stickers-ready` capture (light,
100%, English including `en-XA`) to complete within a five-minute failure deadline before starting
the full desktop matrix and canonical layout/criteria checks. The preflight uses the same capture
script with a separate `build/prototype-preflight` output mount; a startup timeout fails the job,
never admits the full matrix. The workflow retains `prototype-review` for seven days, including
preflight images and failed-capture diagnostics. With `compare_processes=true`, the same
checkout and image run the full Desktop matrix again in twelve fresh processes partitioned
by theme, text scale and language. The light, 100% font captures also start a fresh process
at each viewport width because they run the pixel keyboard audit. The 440 px English capture
includes the expanded English locale. The merge requires a screenshot and criteria entry for
every expected state, plus every canonical layout entry exactly once.
Both captures retain their verdicts and use the same layout and criteria checks.
The image includes Git for the criteria baseline ratchet; checkout retains full history.
The artifact includes screenshots, measured/expected criteria, layout, bounded diagnostic logs,
source commit, tracked input hashes and image ID. A successful capture supplies evidence for
qualitative review; it does not complete that review or prove native client behavior.
Reaction captures cover aggregates, picker, reactor disclosure and pending state in English/Russian,
light/dark, 440/1280 px and normal/200% text. The static regression checks the six-value inventory,
48 px targets and absence of an unapproved double-tap shortcut.

`ui-test.sh prototype` (`make ui-prototype`) uses the lightweight `dyapp:prototype` image
(Debian 12, WebKitGTK 4.1, Xvfb and pinned axe-core; no Rust build). Assets and Python helpers
are mounted, so code edits do not need an image rebuild. Every desktop state is captured in
English/Russian, light/dark, at 320/440/1280 px and normal/200% root text size. An additional
`en-XA` pass at 440 px uses the Spectrum text-expansion bands, with the frozen 70+ character
boundary at 130% of the original length. Captures are 800 px high and save the full page.

Normal light filenames remain `<screen>-<lang>-<width>.png`; variant suffixes are `--dark`
and `--text200` before the language. Double hyphens prevent a dark variant of `profile`
from overwriting the distinct `profile-dark` state. Duplicate names fail before any work.
The script accepts `desktop` followed by optional state names. Use a fresh `/shots` mount
under `build/` to preserve prior captures. `DYAPP_PROTOTYPE_THEME` (`light`/`dark`),
`DYAPP_PROTOTYPE_TEXT_SCALE` (`100`/`200`) and `DYAPP_PROTOTYPE_LANGUAGE` (`en`/`ru`)
select a matrix slice; each defaults to `all`. The English slice includes `en-XA`.
Loading, font/layout readiness, criteria, snapshots and keyboard checks advance only
from their completion callbacks. Each phase gets a fresh 120-second failure deadline;
it never advances a test. Completion cancels the prior deadline. The raw log names the
current shot and phase. The chat edit dialog restores focus to Edit, the photo retention
confirmation to its switch, and the linked-profile review to the Account heading when it closes.
Keyboard JavaScript errors name the current phase, control and expression.
A failed page load or terminated WebKit process stops the run on the
current shot. WebKit also signals load completion after a failed load, so that callback must
leave capture stopped. An incomplete screenshot inventory is an error.
Startup markers distinguish the launcher, Xvfb, GTK and WebKit initialization. A native
Python watchdog also covers blocked initialization or a blocked GTK event loop; only
verified phase progress resets it. It emits thread stacks and exits on failure, and is
cancelled after report completion. Ordinary successful output stays captured.

Each capture writes axe, clipping and dialog findings to `criteria.json`; missing measurements
fail. Clipping checks measure the page, or the focused visible native/ARIA modal and its
viewport bounds. Inactive background is checked in its standalone states; it is not counted
as active modal content. Counterexamples cover foreground clipping, hidden and off-viewport
modals, and restored background coverage after closing. This follows the
[modal interaction model](https://www.w3.org/WAI/ARIA/apg/patterns/dialog-modal/).
Known accessibility/reflow findings live in `tests/scripts/desktop-ui-baseline.json`.
New findings and stale entries fail. The baseline is intersected with every committed version,
so it only shrinks, including manual CI runs; full Git history is required. Dialog and keyboard
failures cannot be budgeted. `check-ui-criteria.py` validates each slice against its expected
shots and the complete matrix. Contrast checks isolate paint behind an opaque native or
ARIA modal, preserving layout. Incomplete contrast for an unambiguously identified node is
rechecked after scrolling it into view and paint completion; only an affirmative pass removes
the incomplete result, and a confirmed failure remains a violation. Unresolvable targets stay
incomplete. Follow-up measurements retain the original DOM-node reference; replacing a node
with another under the same selector cannot clear its earlier result. The audit restores page
scroll and focus, and good/poor scrolled-text fixtures check both contrast decisions and restoration.

Visible out-of-flow opaque menus use separate paint contexts for the foreground and covered
background. Original violations remain. An incomplete contrast result changes only after a
positive measurement of the same unique DOM node. Foreground isolation requires an unchanged
in-viewport popup with plain ancestors and no possible higher paint. Covered-background rechecks
require actual text ranges intersecting the menu body and expose that layer as when the menu
is dismissed; shadow-only or otherwise uncovered targets keep their original context. Clipped,
translucent or potentially covered menus are not eligible. Text clipping still measures menu
content and viewport bounds. A temporary fixed position removes a valid popup's contribution to
ancestor scroll bounds only when every descendant rectangle remains identical; all styles,
priorities and scrolling are restored even on errors. Fixed opaque navigation sidebars use the
same checks. A positioned pseudo-element is proven below the menu only with plain ancestors,
no owner stacking context and a lower root layer; raised or unknown contexts remain ineligible.
Six additional real-DOM cases exercise those decisions, including paint with `pointer-events:none`.
Native select scroll metrics can miss clipped selected text, so touched menu values also require
rendered inspection; a zero metric count alone does not establish full-label visibility.

Sixteen independent popup calibration cases cover readable layers, poor foreground/background,
application-bar ordering, higher overlays with both pointer policies, translucency, clipping
ancestors, viewport overflow, real label clipping, measurement/pinning/paint errors, declaration
priority, uncovered targets and same-selector node replacement. Each case runs through its own
keyboard-fixture completion callback and fresh failure deadline. Style restoration compares
declared properties, values and priorities instead of empty-attribute serialization.
The existing L2/I1 measurement stays in the frozen normal-text
English/Russian 440/1280 light matrix and is checked through `layout.json` and `[layout]`.

The frozen matrix also walks real GDK Tab/Shift+Tab events in DOM order and uses arrow keys
for every native radio-group member. Rendered focused/unfocused pixels must meet WCAG 2.4.13:
3:1 contrast over at least a two-CSS-pixel perimeter area. Entirely obscured focus fails
SC 2.4.11. Escape closes dialogs and restores the declared opener; unsolicited revocation
focuses the next screen heading. The screenshot audit compares focus styles before and after focus
so persistent selection markers do not count as focus indicators. The keyboard audit rejects a double ring and
checks the circular keyboard focus boundary on radios. Counterexamples cover traps, invisible
and double focus, and ignored Escape, alongside axe, dialog and clipping fixtures. The same calibration path
checks queued Refresh success and failure for all four prototype collections. A controlled thenable
settles immediately before same-turn away-and-back navigation; original row identities must survive.
Each case restores its records, loader, screen and focus and has its own completion deadline. A
focus-area failure logs the target geometry and pixel scale and saves the compared frames as
`keyboard-focus-<shot>-before.png` and `keyboard-focus-<shot>-after.png` beside the captures.
The prototype models
these keyboard/dialog transitions without backend actions. A dialog declaring `data-initial-focus`
is checked before the keyboard walker sets its first anchor, so traversal cannot hide an incorrect
initial focus target. Device-code variants declare the code field; contact naming declares its
name field. Rename calibration checks opening and reopening, then deliberately blurs that input
and requires the pre-walk audit to report the missing initial focus. The named `switcher` state
also requires its opener and both identity-menu actions to be enabled, visible and hit-testable
before traversal; a hidden sidebar cannot turn that requested popup into a passing profile shot.
Completed keyboard audits release their retained screenshot before invoking the next-page
callback, on success and failure; ownership regression tests require no garbage-collection wait.
D1's two-line limit stays in the
frozen matrix; stress variants check clipping and accessibility instead.

The ordinary push/PR workflow does not run prototype captures; use the manual workflow above
for the full matrix. Locally, set `DYAPP_PROTOTYPE_THEME`, `DYAPP_PROTOTYPE_TEXT_SCALE` and
`DYAPP_PROTOTYPE_LANGUAGE` to check one theme, text scale or language.

### Android prototype screenshots

`ui-test.sh prototype-android` (`make ui-prototype-android`) does the same for
`clients/android/prototype/index.html` with the same image: every state of
[Mobile screens](../design/mobile-screens.md) in English and Russian, light and dark, at 360 and
412 px wide, at normal and 200% text-only WebKit zoom. Enlarged-text names include `--text200`:
`build/ux-research/prototype-android/<state>[-dark][--text200]-<lang>-<width>.png`.
The capture rejects a document whose initialised screen does not match the requested state,
including an HTTP error page. After font readiness, it rejects horizontal page overflow by comparing
actual root scroll and client widths; full-document PNG dimensions alone are not viewport evidence.
The standard runner serves Android at `/assets/android/prototype`;
custom paired probes may use a different prefix, which must match their requested URL.
The Android contact-safety capture covers number and QR availability, explicit comparison,
verification progress and outcomes, removal of the local mark, new-device acknowledgement,
QR image outcomes and sensitive-copy feedback. The browser fixture checks current geometry and
focus reachability. It also checks that reading, copying, scanning and acknowledging do not mark a
contact verified. Named completions exercise the prototype presentation before native integration.
The Android emulator also delivers real image URIs through the safety screen's activity-result
contract. The test verifies the three localized results and the unchanged stored mark in each case.
The primary instrumentation report requires six native result screenshots at 200% text size.
The exit collector keeps each completed PNG even if another case fails, preserving the original
failure status. A successful run with a missing or incomplete frame fails collection.
The separate Android Visual `safety` suite renders the production Compose page with controlled
contact states. It opens the comparison dialog, drives verify and unverify through the page,
and feeds real matching, foreign and invalid images through the picker callback. A new opening
shows the new-device notice. Each width produces 56 frames across EN/RU, light/dark and 100/200%
text, with current native text geometry and a source-matched capture manifest. The ordinary
Android journey also verifies these state transitions against a real loopback peer.
The API 31 system tests open the real AOSP DocumentsUI window and follow the Images root to the
fixture album. Each confirms the album breadcrumb, selects list view when the picker shows photo
thumbnails and opens its PNG by name. Matching, foreign, malformed and multiple-code files must
show the corresponding result and leave the stored mark clear. The multiple-code case must show the
invalid-image result. The callback test also verifies that a result from a closed safety screen
does not reach the next contact.
The Android contact-verification journey identifies the conversation by a delivered message unique
to the fixture peer. It waits for the safety screen, reports visible controls on a status timeout,
scrolls the action and Back controls into view, and observes the confirmation dialog before tapping
its confirm button. The profile-interest recovery test observes the recovered item before sending
the next invalid paste.
All Settings categories and the three collection detail screens are in the capture inventory.
Collection probes also exercise more than 32 records, search/page bounds, counts and stale refresh
completion through the shared desktop/Android prototype fixture; static fixtures are not native proof.
The production badge oracle covers 0/1/2/9/10/65/1000/unknown for every collection, exact localized
accessible names, circle/capsule geometry and clipping. Pagination and filtering retain the total.
Plain unbadged counts and missing unknown semantics are negative controls; prototype captures check
the same neutral geometry in both languages, light/dark and forced colors at 440/1280 and 200% text.
The open language picker is captured as `settings-language-dialog`; choices follow the prototype
catalogues rather than a fixed three-radio inventory. Catalogue stress checks register additional
languages before initialisation and verify complete labels, locale values, Cancel/Escape and focus.
The capture also requires shared labelled identifier presentation on every code value and rejects
presentation styles that override a hidden state. Identifier checks retain the raw selection and
copy text through asynchronous replacements; list/action checks use current geometry.
The capture rejects text outside the actual bounds of top/back-bar titles, status chips, navigation
labels, unread badges and the wrapping relationship-goal picker. Birth-year checks reject text wider
than even the content-box upper bound; they do not guess the native spinner width. The picker state
also checks native-dialog viewport bounds. This uses font readiness and rendered text rectangles,
not colour samples or guessed positions. The desktop prototype is mounted too, because the Android
one loads its strings. The layout check runs with the `android` baseline.

### Reports on the host

Reports are written to `/reports/<container hostname>/`, a bind mount of `build/linux-reports`
(Linux) or `build/android-reports` (Android) that `docker-local.py` creates as the host user. `ui-test.sh` does not pass `--rm`, so the last containers remain and can be
exported:

```bash
python3 tests/scripts/export-ui-results.py android <dir>   # android-unit-test + android-emulator-test
python3 tests/scripts/export-ui-results.py linux   <dir>   # linux-test
```

The exporter prints `OK ui-export` or mapped failure details. `--raw` keeps
Docker diagnostics; exported reports and application files keep their formats.
`--help` describes the command without accessing Docker.

| Suite | Exported files |
|-------|----------------|
| `android-unit-test` | `gradle-version.txt`, `test-results/` (JUnit XML), `hs_err*.log` on JVM crash |
| `android-emulator-test` | `instrumentation.txt`/`.json`, `*.progress.jsonl`, `instrumentation-<n>.txt` of failed runs, `ready.png`, `logcat.txt`, on failure `failure.png`, `window.txt`; plus `app-debug.apk` |
| `linux-test` | `desktop-ui-results.json`; plus the `dyapp-linux` binary |

Both Android instrumentation runners write a fresh `android-artifacts.json` beside
their test reports before installing packages. It records base/upgrade/test APK hashes,
all native payload hashes and the actual prepared JNA manifest; mismatched JNA,
missing x86_64 JNA/FFI, incomplete JNA/FFI pairs in any additional ABI, or duplicate
native entries fail before installation. The emulator upgrade build retains the base build's
explicit x86_64 selection when reusing its compiled Rust core.
CI's `build-provenance/` records the source HEAD, tools-image ID and actual
container hostname/image/service tuples. Match the hostname to the report directory
to bind a test result to its APK receipt without timestamps or guessed ordering.

CI publishes report files, APK/native SHA-256 inventories and captured Docker logs
in `android-check-output`, including evidence collected after a test failure.

The iOS place-picker journey sends each query in one native typing call and waits for exact field
readback before checking refusal or selecting a suggestion. It waits for the full-width preview
link to be hittable with a stable frame, taps it, then waits for preview navigation before
checking the saved place as read-only accessibility content.
The Android identity-removal journey waits for the cancelled dialog to close before reopening.
It checks the removal read result before interacting with the confirmation checkbox.
The iOS sticker import journey waits for each hittable Files entry along the route from the
picker's current location to the archive. The app's saved-pack or import-error state confirms
the selection completed. The cache budget journey waits for saved-limit
readback or a budget confirmation. The clear control follows Save in Photos.
The Photos pane shows all three download policies. The test waits for the selected row to
reflect the saved setting, then checks it again after relaunch. When a SwiftUI switch exposes a nested native control, the UI test waits for its stable geometry, activates the identified switch once, and waits
for the exposed value to change.
The form reveal helper starts a fresh deadline after XCUITest completes a drag and confirms
that the viewport, its contents or the target moved. A repeated layout still fails the reveal.
iOS bootstrap editor tests wait for keyboard focus and the exact entered address list before
starting a check. The shared loopback setup waits for the check response and keyboard dismissal. It reveals
Continue, waits for an enabled row with a stable frame inside the current viewport, taps its
measured center, and waits for Continue to disappear. The linked-device revocation
journey uses the same measured-center activation for Disconnect before awaiting its confirmation dialog.
The incoming-photo journeys wait for the Chats button to become actionable before opening the list.
The unmetered and network-cost-change tests check the source thread directly after replying.
Only forwarding prepares a second recipient. It waits separately for a stable, hittable Back
button, disappearance of the current thread and appearance of the chat list.
Photo forwarding activates the photo menu by its measured center and selects Forward from the open
menu. The test reveals the destination chat row, taps its measured center, and waits for the chat
composer before checking the forwarded messages. Safety-number opening likewise activates the
chat menu and its item by their measured centers in
the application frame, including fixed header controls outside the scroll viewport.
The Linux and Windows Desktop link-code smoke writes a fixed dummy code to the system clipboard
and sends the OS paste shortcut to the focused device-code field. It checks that a trusted,
cancelled paste leaves the field empty, then requires trusted input and the exact code from an
ordinary paste. On a GitHub-hosted Windows runner it also enables system High Contrast
through `SystemParametersInfoW`, waits for the webview to report active Forced Colors,
and reacquires document focus before sending a native Tab. Setup also checks that a trusted Tab
focuses the checked, enabled storage radio and that its outline stays visible in the system palette.
The link dialog audit records trusted Tab delivery and the focused control separately. It checks
visible focus outlines on a text input and select fixture, the device-code textarea and the Cancel
button, and checks the textarea border in the current palette. The restore transition waits for both the Windows
command and the webview's return to its previous Forced Colors state before later palette audits.
Focus, clipboard writes, trusted paste/input, contrast changes and dialog closure each have their
own completion deadline and a native transition receipt. The separate link command guard runs
after the native dialog closes.

Profile setup, draft saving and place preview use the same measured tap and wait for the
connection screen to close, the saved draft status or the saved preview rows, as applicable.
The publication restart test waits for the draft save
to complete before granting consent. After relaunch, the profile opener waits for either the restored editor
or the ready start link instead of assuming that identity and network loading have already completed.
The one-line interest fixture clears through native keyboard
deletion and asserts the resulting field value before saving.
The iOS private favorite journey waits for Search navigation before revealing the saved profiles
toggle from the top of the form. It opens a collapsed list by a measured tap and waits for the
expanded label before interacting with its rows.
The iOS matched-chat fixture waits for the conversation to open before beginning the peer
presence exchange. The test observes the incoming status, activates System Settings and verifies
that DYApp moved to the background. It reactivates DYApp and waits for the peer to acknowledge
the foreground announcement.
The device notice fixture updates the verified signed device directory and waits for the open
chat to report the change. The iOS audience persistence test starts from a fixture-published owner,
changes the audience in Privacy Settings, then reads it back after a fresh launch.

## Release journey test map

| Journey and expected outcome | Android instrumentation | iOS XCTest | Linux, Windows and macOS native smoke |
| --- | --- | --- | --- |
| Publish a profile and receive signed readback | `ProfilePublishTests.publishThroughTheLocalNodeShowsTheSignedReadback` | `ProfileUITests.testProfileDraftRestartFailedPublishAndSignedReadback` | `desktop-smoke.py` runs `profile-publish-retry` and checks profile readback |
| Recover a saved network draft after restart | `NetworkDraftTests.savedDraftSurvivesRestartAndFailedRowsBlockContinue` | `LaunchTests.testNetworkDraftSurvivesRelaunch` | `desktop-smoke.py` runs `network-check` and `network-restart` |
| Find a verified profile through the local node | `SearchTests.searchThroughTheLocalNodeShowsAVerifiedSample` | `SearchUITests.testInterestFromPublicationMatchesCanonicalSearch` | `desktop-smoke.py` runs `search` |
| Return an incoming like and open the matched chat | `TwoPeerChatTests.aMatchFromLikedYouOpensTheChatWhereEditDeleteAndBlockReachThePeer` | `ChatsUITests.testLikeBackFromLikedYouMatchesAndMessageOpensTheChat` | `desktop-smoke.py` runs `presence-match` |
| Edit and delete a sent message and observe the change on the peer | `TwoPeerChatTests.aMatchFromLikedYouOpensTheChatWhereEditDeleteAndBlockReachThePeer` | `ChatsUITests.testPeerRequestRepliesEditsClearsAndBlocks` | `desktop-smoke.py` runs `chat-open` and `chat-clear` |
| Open a first-message request and deliver a reply to the sender | `TwoPeerChatTests.aRequestOpensFromItsRowAndTheReplyReachesThePeer` | `ChatsUITests.testPeerRequestRepliesEditsClearsAndBlocks` | `desktop-smoke.py` runs `chat-first`, `chat-reply` and `chat-open` |
| Block a contact from an open chat | `TwoPeerChatTests.aMatchFromLikedYouOpensTheChatWhereEditDeleteAndBlockReachThePeer` | `ChatsUITests.testPeerRequestRepliesEditsClearsAndBlocks` | `desktop-smoke.py` runs `chat-block`, `chat-after-block` and `chat-blocked` |
| Keep identity hidden at startup until the correct PIN is entered | `AppLockUITests.configuredLockHidesIdentityUntilTheRightPin` | `AppLockUITests.testPinLocksEveryStart` | Excluded. App lock is a mobile-only feature. |
| Forward a received message into a separate conversation | `NativeForwardUiTests.realShellForwardsReceivedTextAndNativeReceiverUsesTheForwarderAsSender` | `ChatsUITests.testForwardedTextAndPhotoReachAnIndependentChat` | `forward_exchange` runs `forward-send` and `forward-received` with three live identities |
| Open a viewer’s profile from received views | `NativeReceivedViewsUiTests.incomingViewOpensTheExactPeerWhileSendingIsDisabled` | `ChatsUITests.testReceivedViewFromDistinctPeerWhileSendingDisabled` | `desktop-smoke.py` runs `profile-view-send` and `profile-view-receive` |
| Open a profile shared in chat | `TwoPeerChatTests.aRequestOpensFromItsRowAndTheReplyReachesThePeer` | `ChatsUITests.testSharedProfileOpensFromItsCardAndSharesToAChat` | `desktop-smoke.py` runs `share-profile-send` and `share-profile-open` |
| Save a received sticker pack and send a sticker back | `NativeStickerPackUiTests.receivedPackCanBeSavedAndResentFromThePicker` | `ChatsUITests.testReceivedStickerPackCanBeSavedAndSentBack` | `desktop-smoke.py` runs `sticker-send`, `sticker-request`, `sticker-answer`, `peers-sticker-save-reply` and `sticker-reply-seen` |

`make quality` checks for missing or duplicate required journeys and verifies references to
test methods and desktop smoke steps. Mobile-only journeys state a desktop exclusion. Use the [native suite reports](#native-ci-suites-ios-macos-windows)
to verify execution. macOS and Windows native CI build a test-only node from the same checkout and
set `DYAPP_SMOKE_NODE` to its executable. Linux sets the same variable to its adjacent node.
The macOS test step has a 60-minute deadline, including its fixture build. The job leaves time
for setup and diagnostic uploads outside that step. The macOS accessibility audit fits the saved
window to the current monitor work area using native frame insets before restoring it, and still
checks the 440-pixel layout against actual window and WebView readiness.
The paired sticker smoke records `sticker-peer-fetch` separately for the restarted sender waiting
for the reply and the recipient waiting for the saved pack. The case name identifies the endpoint.
The desktop runner checkpoints completed cases in its result manifest so a runner stop can
retain earlier results. With a configured node, the runner fails if any required desktop step
lacks a passing case. The harness waits for the node's TCP listening event for the configured loopback address, with a
fresh deadline for each launch. It retains the process output for diagnosis.
A missing configured node fails the run. The publication restart fixture waits for the
committed cursor signal on all three platforms. Linux tests the notification action through a
D-Bus fixture. The Windows and macOS smoke fixtures capture the delivered notice and invoke its
shared activation handler, then wait for the window to become visible.
Android and iOS parity and the desktop redesign use the same product journeys where the
feature exists on each platform. The Android and iOS sticker journeys simulate a metered network to
exercise explicit loading after the peer’s blob expires. The Android test opens the picker from
its fixed composer toolbar, then scrolls within the picker. It waits for the recipient to store the
sticker envelope before expiring the media and opening the conversation. Its request stage
waits for the enabled control, invokes its Compose click action, and observes the requested
and saved states. The Android signed-publication journey waits for the confirmation dialog to
close and uses the current layout to reveal the readback. The iOS fixture waits for the test’s
resume signal on a dispatch worker with a bounded deadline. After relaunch, XCTest waits for the
recovered publication version in the editor, then uses a fresh deadline and current geometry to
reveal and verify the signed profile readback. The macOS Tauri migration uses the desktop smoke
column.
Bootstrap-node operation, account-free release packaging, operator manuals and repository
practices have their own acceptance checks and do not require a client UI journey.

The iOS contact-list and Privacy manual journeys complete loopback network setup before opening
Privacy. The `PeopleSettingsUITests` journey seeds two blocked and two passed fixture peers through
the active identity's native session. The fixture injects a read error inside the session call for
the first explicit blocked-list refresh after seeding. The visible rows stay intact. The journey retries the read, undoes one row from each list,
reopens the identities and checks ownership. The fixture is compiled only in debug UI test builds.
Contact-list operations capture the selected session before asynchronous work and discard results
when ownership changes.

## Advisory native parity inventory

This inventory maps user-facing scenarios to mobile native tests and Desktop smoke steps.
`tests/test_release_journeys.py` checks that each backtick reference exists. It requires the
promoted Desktop mappings for profile interests and photos, the identity persistence notice,
search cancellation, saved-profile collection search, private favorites and notes, device notices,
and the media cache. It also requires the promoted iOS mappings for blocked contacts, passed
contacts and saved sticker management. Missing rows, exclusions and removed required references
fail the gate for those platform cells.

For unpromoted cells, `Missing` records work outstanding and `Excluded. <reason>` records an
intentional platform difference. Promote a cell in the same change that records accepted native
evidence and adds its exact test or smoke steps to the required set. Local inventory validation
checks references. The native jobs execute the scenarios and record their own results.
The Android identity removal test scrolls the local chat-data warning into view before confirmation.
The iOS identity removal tests check the local chat-data and backup warnings in English
(`LaunchTests.testSettingsRemoveCancelThenSelectSurvivorAfterConfirm`) and Russian
(`LaunchTests.testRemovalConfirmationRussianAndPseudoLanguage`).

The iOS typed-profile journey submits the corrected height and waits for its keyboard to dismiss
before editing About. When clearing interests, the journey reveals each remaining row above the
refocused editor and checks its value before removing it.

The Desktop profile restart case waits for the over-limit paste rejection, then checks the
rendered interest rows and the draft returned by `load_profile` before any further save. The
Desktop employer search case checks that a manually added company keeps its semicolon and comma,
and that removing the matching company from a multiline addition restores the original profile.
The Desktop profile-photo journey waits for a new completion signal from each move and confirmed
removal before checking the preview or saved draft.

Android's API 31–37 snapshot policy matrix is covered by `SnapshotPolicyTests`.

| User scenario | Android native evidence | iOS native evidence | Desktop native evidence |
| --- | --- | --- | --- |
| Open first-run receive and network setup | `FirstRunReceiveTests.explicitReceiveRestoresWithoutAnotherIdentityAndCancelPreservesTheDraft` | `LaunchTests.testFirstRunReceiveOpensNetworkSetup` | `network-launch` |
| Reopen the selected identity with the same Peer ID | `NativeSlotsTests.createSwitchAndReopenUseTheSameVerifiedNativeIdentities` | `LaunchTests.testRelaunchKeepsPeerId` | `pick-restart` |
| Create and switch identities without replacing keys | `AppUITests.addSwitchAndRelaunchKeepTheChosenIdentity` | `LaunchTests.testSettingsCreatesAndSwitchesWithoutReplacingKeys` | `readd` |
| Confirm identity removal and retain a survivor | `AppUITests.removingTheActiveIdentityErasesItsKeyAndReturnsToThePicker` | `LaunchTests.testSettingsRemoveCancelThenSelectSurvivorAfterConfirm` | `remove-ready` |
| Recover a missing identity credential without replacement | `AppUITests.interruptedSaveIsRecoveryNotANewIdentity` | `IdentityRecoveryTests.testMissingSlotKeyShowsRecovery` | `missing-key` |
| Show and acknowledge the identity persistence notice | `IdentityDurabilityTests.retiredAcknowledgementCannotDismissAnEqualSuccessorAndSyncedResultClearsNotice` | `PersistenceNoticeUITests.testIdentityPersistenceNoticeInEnglish` | `corrupt-pointer-pick`, `pick-restart` |
| Lock protected content until the correct PIN | `AppLockUITests.configuredLockHidesIdentityUntilTheRightPin` | `AppLockUITests.testPinLocksEveryStart` | Excluded. App lock is a mobile-only feature. |
| Hide app-switcher content in every lock mode | `AppLockUITests.screenshotSettingSurvivesRecreateAndKeepsRecentsHidden` | `AppLockUITests.testAppSwitcherCoverDoesNotRequirePin` | Excluded. App-switcher snapshots are mobile OS surfaces. |
| Use biometrics and device credentials for app lock | `AppLockBiometricTests.settingsBiometricSharesPinAdmissionAndReportsRefusal` | `AppLockUITests.testBiometricsLockEveryStart` | Excluded. Biometrics and device credentials are mobile-only. |
| Persist language and appearance choices | `AppearanceTests.aPickedLanguageReturnsToSettingsAndSurvivesARelaunch` | `LaunchTests.testAppearancePersistsAcrossRelaunchInEnglish` | `settings-english` |
| Validate and recover a saved network draft | `NetworkDraftTests.savedDraftSurvivesRestartAndFailedRowsBlockContinue` | `LaunchTests.testNetworkDraftSurvivesRelaunch` | `network-restart` |
| Edit and validate profile fields across restart | `ProfilePublishTests.aHeightIsShownClearedAndARefusedOneSaysWhy` | `ProfileUITests.testTypedFieldsRefuseBadHeightAndSurviveRestart` | `profile-restart` |
| Edit canonical profile interests without unrelated data loss | `NativeProfileInterestDraftTests.unrelatedSavePreservesTagsAndExplicitEmptyClearsAfterReopening` | `ProfileUITests.testInterestEditingSurvivesUnrelatedSaveAndRestart` | `profile-save`; `profile-restart` |
| Add, reorder and remove profile photos | `ProfilePhotosTests.sixPhotosDisableAddAndTheEditorMovesAndRemovesThem` | `ProfileUITests.testPhotosAddMoveRemoveSurviveRestart` | `profile-save`; `profile-backup-restore`; `profile-restart` |
| Select a suggested profile place | `ProfileDraftTests.placePickerSavesOnlyASuggestedPlace` | `ProfileUITests.testPlacePickerSavesOnlyASuggestedPlace` | `profile-save` |
| Publish a profile and receive signed readback | `ProfilePublishTests.publishThroughTheLocalNodeShowsTheSignedReadback` | `ProfileUITests.testProfileDraftRestartFailedPublishAndSignedReadback` | `profile-publish-retry` |
| Resume an interrupted confirmed publication | `ProfilePublicationRestartTests.savedPublicationSurvivesProcessRestart` | `ProfileUITests.testTerminationDuringProofResumesTheConfirmedPublication` | `profile-recover` |
| Apply offered search filters and reject bad ranges | `SearchTests.offeredFiltersCheckTheAgeAndNarrowTheSample` | `SearchUITests.testSampleOffersFiltersThatRefuseBadRanges` | `search` |
| Filter search by employer with a privacy notice | `EmployerSearchTests.employerFilterRemovesAndRestoresAProfileWithLiteralPunctuation` | `SearchUITests.testEmployerModesFilterTheVerifiedSampleAndShowThePrivacyNotice` | `search` |
| Find and open a verified profile | `SearchTests.searchThroughTheLocalNodeShowsAVerifiedSample` | `SearchUITests.testInterestFromPublicationMatchesCanonicalSearch` | `search` |
| Continue a signed search without resubmitting changed filters | `SearchPaginationTests.continuationKeepsTheOriginalQueryAndOnlyAddsVerifiedResults` | `SearchUITests.testContinuationKeepsOriginalQueryAndOnlyAddsVerifiedRows` | Missing |
| Cancel a superseded search without changing its successor | `SearchPresentationTests.oldCancelAndLateCompletionCannotAlterASuccessorOrItsOfferedFields` | `SearchUITests.testCancelKeepsReplacementAfterLateCompletion` | `mixed-add`; `readd` (held late completion in the native WebView) |
| Return an incoming like and open the matched chat | `TwoPeerChatTests.aMatchFromLikedYouOpensTheChatWhereEditDeleteAndBlockReachThePeer` | `ChatsUITests.testLikeBackFromLikedYouMatchesAndMessageOpensTheChat` | `presence-match` |
| Reply to a first-message request | `TwoPeerChatTests.aRequestOpensFromItsRowAndTheReplyReachesThePeer` | `ChatsUITests.testPeerRequestRepliesEditsClearsAndBlocks` | `chat-first`; `chat-reply` |
| Edit and delete a sent message on the peer | `TwoPeerChatTests.aMatchFromLikedYouOpensTheChatWhereEditDeleteAndBlockReachThePeer` | `ChatsUITests.testPeerRequestRepliesEditsClearsAndBlocks` | `chat-open`; `chat-clear` |
| Mute, clear and block a conversation with confirmation | `TwoPeerChatTests.aMatchFromLikedYouOpensTheChatWhereEditDeleteAndBlockReachThePeer` | `ChatsUITests.testPeerRequestRepliesEditsClearsAndBlocks` | `chat-clear`; `chat-block` |
| Forward received text into an independent conversation | `NativeForwardUiTests.realShellForwardsReceivedTextAndNativeReceiverUsesTheForwarderAsSender` | `ChatsUITests.testForwardedTextAndPhotoReachAnIndependentChat` | `forward-send`; `forward-received` |
| Exchange a chat photo through the native clients | `NativePhotoExchangeTests.receivedJpegUsesItsFullSelectorAndBlockClearRefuseTheCachedOriginal` | `ChatsUITests.testForwardedTextAndPhotoReachAnIndependentChat` | `photo-seen` |
| Apply the network-dependent photo download policy | `NetworkTypeTests.onlyExplicitlyUnmeteredNetworksAllowAutomaticDownloads` | `ChatsUITests.testPhotoDownloadPolicySurvivesRelaunch` | `settings-privacy-restart` |
| Open and reshare a profile received in chat | `TwoPeerChatTests.aRequestOpensFromItsRowAndTheReplyReachesThePeer` | `ChatsUITests.testSharedProfileOpensFromItsCardAndSharesToAChat` | `share-profile-send`; `share-profile-open` |
| Open the exact peer from received views | `NativeReceivedViewsUiTests.incomingViewOpensTheExactPeerWhileSendingIsDisabled` | `ChatsUITests.testReceivedViewFromDistinctPeerWhileSendingDisabled` | `profile-view-send`; `profile-view-receive` |
| Search the complete saved-profile collection (Desktop also verifies the local contact name) | `LocalCollectionViewTests.pagesAreBoundedAndSearchFindsTheCompleteTargetBeyondTheFirstPage` | `LocalCollectionUITests.testSavedCollectionSearchesTheCompletePeerID` | `saved-profile-pagination` |
| Manage the blocked contact list | `IdentitySettingsTests.retryAndUnblockEmptyTheBlockedPeopleList` | `PeopleSettingsUITests.testContactListsRetainRowsOnFailureAndStayWithTheirOwner` | `moderation-en` |
| Restore a passed contact from Settings | Missing | `PeopleSettingsUITests.testContactListsRetainRowsOnFailureAndStayWithTheirOwner` | Missing |
| Save a private favorite without creating a public like | `NativePrivateContactTests.privateChangesPersistAndStaySeparateFromPublicDraftLikesAndChats` | `NativeFavoritesTests.testPrivateFavoritePersistsAcrossReopenAndDoesNotCreateALikeOrChat` | `private-contact-save`; `private-contact-clear`; `private-contact-untouched` |
| Save and clear a private contact note | `NativePrivateContactTests.privateChangesPersistAndStaySeparateFromPublicDraftLikesAndChats` | `NativeContactNoteTests.testExactPrivateTextReopensWithoutLikeAndRemainsIsolatedAndClearableWhenBlocked` | `private-contact-save`; `private-contact-clear`; `private-contact-untouched` |
| Compare contact safety and change the verified mark | `ContactVerificationJourneyTests.verifyUnverifyAndAcknowledgeARealDeviceChange` | `ChatsUITests.testVerifiedMarkUpdatesChatListAndCanBeRemoved` | `safety-number` |
| Show and acknowledge a verified contact's new device | `ContactVerificationJourneyTests.verifyUnverifyAndAcknowledgeARealDeviceChange` | `ChatsUITests.testRealDevicePublicationRaisesOneNoticeAndClearsTheMark` | `device-notice-baseline`; `device-notice-ack`; `device-notice-reopen` |
| Link, list and revoke an additional signed device | `NativeLinkJourneyTests.confirmedOwnerTransfersPrivateStateAndReceiverCompletesEnrollment` | `DeviceLinkUITests.testReceiveInstallListsAndRevokesTheOtherDevice` | `link-send`; `link-disconnect` |
| Save a received sticker pack and send a sticker back | `NativeStickerPackUiTests.receivedPackCanBeSavedAndResentFromThePicker` | `ChatsUITests.testReceivedStickerPackCanBeSavedAndSentBack` | `sticker-send`; `sticker-request`; `sticker-answer`; `peers-sticker-save-reply`; `sticker-reply-seen` |
| Browse and manage the saved sticker collection | `NativeSavedStickerCollectionTests.freshIdentityCanReadLocalPacksAndRejectedInputPreservesTheCollection` | `ChatsUITests.testSavedStickerFileImportSurvivesRelaunch` | `import`; `restart` |
| Persist and clear the media cache budget | `NativeMediaCacheTests.actualClearRequiresConfirmationAndKeepsUnrelatedPrivateState` | `NativeMediaCacheTests.testConfirmedClearPreservesBudgetPrivateNoteAndFavorite` | `media-cache-configure`; `media-cache-clear`; `media-cache-reopen` |
| Navigate all settings categories independently of identity data | `SettingsHubTests.categoriesHideCollectionsAndRestoreShellOnBack` | `LaunchTests.testSettingsHubSeparatesEveryCategoryFromIdentityData` | `settings-english` |
| Refresh diagnostics for the selected identity | `NativeClientDiagnosticsTests.refreshShowsMeasuredTrafficForOnlyTheSelectedIdentity` | `NativeMediaCacheTests.testDiagnosticReadsUseTheOpenedIdentity` | `search` |
| Keep updates disabled until a verified feed is published | `UpdatesCardTests.updatesStayDisabledUntilTheFeedIsPublished` | `UpdatesSectionTests.testUpdatesStayDisabledUntilTheFeedIsPublished` | Missing |
| Deliver private background mail notice text | `WorkerStickerNoticeTests.backgroundStickerPostsPrivateOsNoticeButMutedAndOffPassesStayQuiet` | `MailNoticeAdapterTests.testCoreTextIncludingStickerAndMarkupIsPresentedLiterally` | Excluded. Mobile background jobs and OS notices are platform-specific. |
| Consent to provider-backed push notifications and opt out | Missing | Missing | Excluded. Provider device tokens are a mobile platform flow. |
| Unmatch, report and locally reset a contact | Missing | Missing | Missing |

## Release epic coverage

| Release epic | Disposition | Existing journeys or exclusion reason |
| --- | --- | --- |
| Finish iOS v0.0.1 with Android parity and shared core | Covered. | Publish a profile and receive signed readback; Find a verified profile through the local node; Open a first-message request and deliver a reply to the sender |
| Bootstrap node: a working, tested network node on Linux | Excluded. | Operator/node implementation has no client UI journey. |
| Epic: network names for independent networks | Covered. | Recover a saved network draft after restart; Find a verified profile through the local node |
| First client release: core scenarios in all five apps | Covered. | Publish a profile and receive signed readback; Open a first-message request and deliver a reply to the sender; Edit and delete a sent message and observe the change on the peer |
| Likes and matches as private P2P messages | Covered. | Return an incoming like and open the matched chat |
| Practices D: product and UX | Excluded. | UX practice/review process, not a separate product feature. |
| Close bootstrap test-coverage gaps found by the edge-case audit | Excluded. | Test-coverage work is verified by its own tests, not a user journey. |
| Practices A: agent process and flow | Excluded. | Agent process has no product UI. |
| Practices C: security assurance | Excluded. | Security assurance has its own controls and no additional UI feature. |
| Delete and edit messages | Covered. | Edit and delete a sent message and observe the change on the peer |
| Practices B: hidden quality debt | Excluded. | Quality-debt work has no product UI. |
| Finish bootstrap v0.0.1 manuals and operator-facing design | Excluded. | Operator manuals and documentation have no client UI journey. |

The checker rejects a missing, duplicate or unknown epic, a missing mapped journey and an exclusion
without a reason. These are classifications of existing release scope, not permission to add an
epic without updating this inventory.

## Native CI suites (iOS, macOS, Windows)

`LaunchTests.testLanguageOpensSystemSettings` hands off to iOS Settings, selects Russian in the
real system picker and relaunches DYApp with the PIN it set before opening Settings.
`project.yml` declares English and Russian in `knownRegions`, so the per-app Language row exists;
a repository contract test rejects dropping either locale. The test checks the Russian lock screen,
unlocks and checks the Russian Appearance title.
An XCTest teardown block restores English in the system picker even after a failed assertion
and verifies the English lock screen and Appearance title after reopening and unlocking.

Profile UI tests scroll to the recovery owner row at enlarged text and use the readback element’s
visible geometry for text assertions, since a static label may have no activation point. The network
failure journey waits for the completed check before scrolling to its result rows. Chat setup
failures include the final connection check status in the XCTest assertion.

The native Desktop two-peer journey runs `media-cache-configure`, `media-cache-clear` and
`media-cache-reopen` after sticker exchange. It uses real IPC to check exact budget and retention
readback after restart, invalid input, confirmation before clearing a seeded original, and
preservation of the chat reply, private note, favorite and saved sticker pack.

The `native - ios unit` job runs `DYAppTests` from the shared simulator build.
The `native - ios launch` job runs `LaunchTests` from the same build with its own deadline.
In the search cancellation journey, the fixture releases a successful response with a distinct
row after its replacement completes. The heading and first result must remain those of the
replacement.
The `native - ios search` job starts loopback providers for signed pagination, a completed empty
sample, a malformed cursor and an unanswered request. The runner waits for each provider's ready
report before launching XCTest. Provider ports are unique and disjoint from the mailbox-refusal
fixture. Each provider logs search request stages and response delivery events by request ID in its
fixture log. The tests wait for completed search status and check the actions offered for each outcome.
The first-run receive case stays in its isolated Main step, and altered link rejection
stays in Conversations. Main runs `PersistenceNoticeUITests` and exports the identity
persistence captures alongside the app lock and linked-device captures.
This split keeps the Main XCTest suite within its budget and preserves the reserved
time for isolated tests and diagnostics.
Release acceptance waits for every iOS shard on the tag. Safety QR scanning decodes the single
Byte-mode segment from the Vision `CIQRCodeDescriptor` error-corrected payload, using its symbol
version for the count width; `payloadData` is only an exact-match fallback when no descriptor exists.
Failures distinguish nil, empty and populated Vision payloads and report descriptor, version, stream
and decoded sizes for the rendered code, prepared PNG, ASCII fixture and independent Core Image
ASCII and binary controls. All inputs use the production Vision handler, simulator CPU selection and
revision fallback. Fixed parser vectors cover both count widths, padding, truncation, unsupported
modes and additional segments.

The shared native desktop peer flow uses two live identities. When opening a peer from verified
search, the smoke follows the available pages and starts a fresh search when a completed sample
omits the peer. It uses a 30-second lookup deadline and reports the final search status or error.
The first-message checks load the known peer through signed direct profile lookup before opening
the production profile and chat UI. The recipient opens the incoming
like from Liked You, likes back, checks the visible match, and opens an enabled chat composer
from the matched profile. This flow runs on Linux, Windows and macOS.

The Apple release job inspects the iOS IPA for the `AppIcon` declaration, compiled asset
catalog and referenced primary icon PNG resources. `tests/test_apple_packages.py` exercises
the check with an IPA fixture whose icon resource is missing and one that includes it.

The shared desktop search smoke publishes a fixture with a company, checks the localized
visibility notice and waits for each employer search to complete. It verifies both matching
and nonmatching company names, including case and whitespace normalization.
The Android employer journey uses the signed pagination fixture. It checks that adding `Acme; Inc`
removes the fixture row from a fresh sample and removing the item restores that row.

iOS photo download settings show a loading row until the current policy is read. The profile
editor dismisses the keyboard when the owner submits the name field, and a chat's profile
button accepts taps across its avatar and name.

The iOS originals-cache settings scenario edits the budget via visible native controls in English
and Russian, waits for the saved value, exercises cancellation and confirmation of Clear, and
verifies the budget on relaunch. The chats shard exports screenshots of the settings and clear
confirmation for both languages with the tested source revision and simulator binary hash.

These run only in `ci.yml`; see [ci-matrix.md](../development/ci-matrix.md#ciyml-jobs).

- **macOS:** Cargo runs the shared desktop unit tests with `DYAPP_TEST_KEYCHAIN=1`.
  `build-macos-client.py --profile debug --features ui-smoke` assembles a real
  `.app`; `desktop-smoke.py` tests its bundled executable. Native window events
  signal resize/hide/show readiness. The Mac driver uses process-bound markers
  and kqueue for Dock reopen and registered tray callback coverage, without
  coordinate clicks. The reopen driver also runs `macos-template.swift`: a real `NSStatusItem`
  renders the checked-in template under `.aqua` and `.darkAqua`, requiring different nonempty
  monochrome bitmaps without Accessibility or Screen Recording permissions. Release builds omit
  these test hooks.
- **iOS:** XcodeGen 2.46.0 generates `clients/ios/DYApp.xcodeproj` after
  `build-apple-core.sh ios-simulator-arm64`. `apple-test-in-ci.py` builds and ad-hoc signs
  the ARM64 simulator products and builds the loopback node once. The fixture waits for that
  process to announce the expected TCP listener. If it exits or misses the readiness deadline,
  check `node.log` for store opening, network initialization, listener binding and service
  initialization. Branch CI restores Cargo
  and Xcode DerivedData build caches and still runs both build commands on a cache hit.
  Only `main` saves the caches.
  The Xcode cache key includes the Xcode version and build, Rust lockfile and XcodeGen project spec.
  Compare successful cold and warm runs with the same Xcode version, including cache overhead.
  Screenshot text-size modifiers resolve fixture launch arguments only in Debug. The release
  producer builds the device executable and scans it for test hooks before packaging it. Simulator jobs
  consume that archive with `test-without-building`. Sticker exchange, profile sharing
  and incoming profile history use a fixture that activates the loopback network and publishes the
  owner profile through Rust. The profile suite still exercises publication through the UI.
  GitHub Actions retries failed XcodeGen archive downloads and verifies the pinned SHA-256 before extraction.
On XCTest failure, the runner saves the result summary when available and prints up to ten bounded
failure messages in the CI log.
  `check-apple-results.py` and `check-flaky.py` validate its nonempty inventory.
  The artifact also keeps the runner's `DYApp*` crash reports in `crash-reports/`: a test
  that ends with "application is not running" says nothing about why, and the report does.
  When there is a crash report, `app-errors.log` keeps the app's error, fault and exception
  log lines: a report for an uncaught exception may carry neither its reason nor its backtrace.
  For a macOS window that does not open, `gh run rerun <id> --failed --debug` adds
  `window-diagnostics/` to the artifact: the saved state folder, the app's defaults, and the
  app's system log lines about windows and restoration. Ordinary runs skip this step.
  Published-owner setup logs an immediate `ChatTestPeer.prepareOwner` error into the compact
  chat-peer artifact, then reloads and records active-network state after successful creation.
  This distinguishes fixture activation/publication failure from a stale UI network observation.
  The global published-owner helper taps Create directly in fixture mode and waits for both
  `settings-open` and `chats-open`, so callers cannot start while the main navigation is incomplete.
  It does not reuse the ordinary global creation helper that also opens Network connection.
  Shared identity-creation helpers tap stable Create geometry and wait for the network editor or
  its activation link before returning to the caller. This prevents a dropped initial tap from
  being misreported as a later form-reveal failure.
  The DEBUG-only `--device-passcode` and `--no-device-passcode` launch arguments make the shared
  device-owner gate deterministic for app-lock and full-access operation tests across simulators
  with different credential settings.
  The DEBUG-only `--ui-test-corrupt-network-draft` argument seeds a malformed draft in the
  selected UI-test slot after creation; it never runs in release builds.
  The DEBUG-only `--ui-test-fail-publish` argument makes profile publication fail as if the
  active network were unavailable, while the local node keeps running for later cases.
  Before XCTest, the runner builds a host `dyappd`, generates a low-cost test key and starts
  it on `127.0.0.1:33445` for the native network UI cases. Its node ID, log and build output
  stay in `$RUNNER_TEMP/apple-results/`; the runner waits at most 30 seconds for its loopback
  listener and terminates the process after tests. It never contacts a public bootstrap node.
  Shared native unit tests first discover the local node's Peer ID, then check a pinned address:
  the active file must be absent before Activate and contain that address afterward. iOS
  UI tests show Continue disabled before Check, enabled after the local node answers, and
  open the profile editor after explicit activation. The shared loopback editor retries an
  explicitly completed unreachable check within the original 30-second deadline instead of
  waiting idle after the native attempt has already failed.
  The failure cases use `127.0.0.1:33446` as a closed loopback endpoint, alongside malformed,
  repeated and invalid-pin rows. They assert the row order and keep Continue disabled when no
  compatible node answered.
  The main iOS suite starts a second local listener on `127.0.0.1:33447` that accepts TCP
  without answering the peer handshake. The isolated receive and profile-view cases do not
  use this listener.
  Shared native tests cancel that pending check and retry it while asserting the previously
  activated network remains unchanged. The iOS Launch UI test waits for a Debug-only readiness
  marker after the session is retained. The fixture holds presentation of the first result until
  Cancel or navigation away, while the real worker runs concurrently. The retry has the ordinary
  native deadline and must report Unreachable. The case checks the same saved draft after restart.
  Another shared unit case derives a valid wrong pin from the local node's Peer ID and checks
  both wrong-peer and wrong-network results with fresh sessions; both must reject Activate.
  iOS UI cases show the wrong-network row and disabled Continue for a named network
  against the public loopback node.
  `apple-test-in-ci.sh` exits 2 unless `GITHUB_ACTIONS=true`, so there is no supported local
  command. On a Mac you can run `tools/scripts/build-apple-core.sh`, generate the project with
  XcodeGen and run the scheme in Xcode yourself; that path is not scripted.
- **Windows:** `cargo build` + `cargo test --manifest-path clients/windows/Cargo.toml`, then
  `desktop-smoke.py` on the exe; artifact `windows-app-and-ui`. Locally on Windows:
  `cargo test --manifest-path clients/windows/Cargo.toml --locked` and
  `python tests/scripts/desktop-smoke.py build/debug/dyapp-windows.exe` (report goes to
  `%RUNNER_TEMP%` or `/reports/%HOSTNAME%`, so set `RUNNER_TEMP`).

Desktop smoke reports a case as failed with a null exit code if its launcher raises
before returning a result, including when the per-case deadline expires. A ready-screen
hidden-layout failure also lists the rendered `[hidden]` element IDs or tags with computed display,
inline display and classes in its reason.
Age and height filters are direct grid fields with their own `hidden` attributes instead of
dynamic `display: contents` wrappers. The existing filter helper updates each field in the group,
so unsupported filters stay out of the layout and disabled inputs stay out of the query. Search
recovery failures include the scenario, expected and actual text, both recovery-action states and
failure details. Recovery fixtures return empty metadata arrays for `contact_names` and
`place_countries`; only `search_profiles` returns a result object, allowing partial results to
reach their dedicated presentation. Search-result label failures report the actual tag, expected
and actual text and identifier-chunk count so fallback Peer IDs can be distinguished from a stale
formatting pass. The assertion accepts the documented CODE/short-Peer-ID fallback with unchanged
raw text, while a SPAN display name must remain outside identifier formatting.

### Native iOS accessibility audits

The existing EN/RU iOS Profile and Settings journeys run the native XCTest accessibility
audit after editor, preview, Photos, Privacy and Notifications controls become ready. Each finding
records the app-reported current content-size category when `app-ready` exists (`not-present` in the
caption-only fixture) and the element's label/value/debug details.
XCTest
keeps an `accessibility-audit-<state>-<language>` text attachment in the result bundle after
each completed call. The receipt includes the actual simulator OS version and elapsed time.
On an audit finding, an attachment also records the audit type, the native explanation and any
available element identifier, type and frame. When XCTest supplies no element, the receipt compares
the visible form geometry before the audit and at the finding using frame and count data.
The first unattributed finding of each audit type also retains a screenshot of the current app
viewport as `accessibility-audit-<state>-<language>-type-<raw value>`. XCTest still fails the
test for the finding. On failure, the exporter also writes the named test, receipt name and full
text to `audit-findings.txt`, prints them to the job log and includes the report in the compact
failure-summary artifact.
The Profile and Settings CI shards set the simulator Dynamic Type to `accessibility-medium`
before running XCTest. The audited journeys use the simulator preference and assert the
rendered category in their screenshot geometry. Profile waits for the editable Bootstrap nodes
row, enters the address and activates Check connection. It waits for keyboard dismissal before
revealing the result row, which can be virtualized while the keyboard is open. The signed Profile
readback journey scrolls back to Save from the pending changes note and verifies that the accepted
version still contains the original name. Profile birth-date labels, Preview text and the Photos
heading and hint use `DynamicCaption`, a `UILabel` with the system preferred font, intrinsic
multiline sizing and `adjustsFontForContentSizeCategory` enabled, so native Form rows can grow during
Dynamic Type changes. Its sizing uses the iOS 15-compatible `CGSize` proposal, not the iOS 16-only
`ProposedViewSize` API. The Desktop Settings icon regression also installs after locale readiness,
preventing an early icon module from being erased by `textContent` localization. The Photos journey records the fully visible retention note,
which takes its ideal multiline height at the available width. At accessibility sizes the retention
label spans the row above the native switch. On iOS 16 and later, the same label and switch stay
in the row when Dynamic Type changes its arrangement. The switch exposes the same localized
label to VoiceOver. Use
`xcrun simctl ui <device> content_size accessibility-medium` to prepare a simulator for running
those journeys from Xcode.
Use the retained iOS 18.5 runner for release acceptance and verify its version in the receipt.
The audits require iOS 17 or later in fixture-enabled tests. The production app supports iOS 15.
The separate `testHideThenPublishShowsAgain` journey requires Hide to be disabled before the first
publication, the hidden notice to survive a relaunch and a new signed publication to remove it.

A fixture-only launch uses a UIKit container with one 16 × 16 point system button. The main iOS
shard checks that the button's measured accessibility frame has a dimension below 44 points
and that the native hit-region audit finds it by identifier. The fixture records every audit
callback and handles the specific expected finding. The Settings shard runs a bilingual positive
fixture at `accessibility-medium`. It renders the localized saved-limit and employer-notice
captions with their production text styles, using the localized employer key on the same
native audit path as saved-limit and passing string objects to the saved-limit `%@` placeholders
just as the production formatter does. Both captions use `DynamicCaption` for native preferred-font
rendering and wrapping, must be fully visible, and the fixture expects the
native Dynamic Type and contrast audits to report no finding for either caption. A matched finding
retains its screenshot in the compact evidence artifact for foreground/background inspection. This
separates the basic text presentation from the surrounding screen and scroll state.
The ordinary audits report every finding through XCTest.

#### Why

The existing journeys supply a ready screen and language without launching the app again.
The system preference lets the native auditor vary the category when checking whether text scales.
The negative fixture verifies the native auditor separately from those journeys. Recording the
runner's OS avoids assuming that an available simulator matched the release acceptance runtime.
The bilingual Search capture journey calls the same full audit after the Search button, result row
and country filter become ready. Its native acceptance receipts remain required before adoption.

### Writing Apple clients without a Mac

Swift compiles and lints only in CI, so these save a round trip of about 30 minutes:

- A new Swift file goes into both `project.yml` files. The macOS unit test target lists its files;
  the other test targets take whole folders.
- A push cancels the running `ci`, so hold it while a run is the evidence you are waiting for.
  The iOS job reserves its last ten minutes for diagnostics and artifact upload by capping XCTest
  at a one-hour deadline set before checkout. That budget includes preparation and
  both isolated invocations in the main shard. The job allows ten more minutes for diagnostics.
  Individual XCTest cases also have a ten-minute maximum execution allowance.
  First-run receive and incoming profile view run after the main suite in separate required
  eight-minute steps. Each isolated test runs once so a failure leaves time for diagnostics.
  Their reports are under `apple-results/first-run-receive` and
  `apple-results/incoming-profile-view`. CI exports English history and profile screenshots
  to `ios-screen-evidence-incoming-profile-view` and the Russian pair to
  `ios-screen-evidence-chats`, with source and binary hashes. The exporter requires nonempty
  measured rectangles inside the viewport, the matching locale and observed Accessibility Medium.
  The incoming-profile-view screen ties refresh and navigation to its outer form lifetime so
  scrolling its rows does not retire the current opening. The history uses a scroll view with
  materialized bordered buttons whose accessibility labels include the peer and date. Settings
  presents history in a sheet attached to the screen, keeping it open when form rows recycle.
  The Chats artifact also requires EN/RU Accessibility Medium originals for the safety number,
  comparison guidance, verified mark and removal confirmation. The iOS comparison sheet scrolls
  at large text sizes while Done stays visible. The verification and new-device journeys start
  from the published owner fixture on the loopback node. The verification tests check the mark in
  the chat header and list, remove it, then verify that it disappears from the header. The removal
  journey waits for the destination after each chat or profile navigation, scrolls the profile
  until its removal button is visible, and uses the button's stable accessibility frame. A signed
  device addition also produces localized originals of the notice and its acknowledgement button.
  The native test checks the mark clears and the notice stays gone after acknowledgement. The Chats
  diagnostics journeys capture the localized metric labels and Refresh in the About pane.
  Native iOS jobs retry a failed shared simulator product download once. A second failure
  stops the job before XCTest.
  The iOS Profile refusal check reads the localized label from the same accessibility snapshot
  that verifies the entire row is visible. The test reports the actual label and then checks that
  consent was cleared and the signed profile remains readable.
  The EN/RU publication journeys probe Dynamic Type at the editor's visible Save and Add photo
  controls. `DynamicCaption` reports its actual UIKit font point size as the accessibility value only
  under this evidence fixture, separating font scaling from layout/audit findings. Both record the
  current form geometry at the finding. If a probe leaves the native
  Form at its bottom offset with no visible cells or drag anchors, the journey makes one native
  downward swipe on the collection view before using geometry-based reveal again. The journey
  reveals the top photo control before the full editor audit, so Dynamic Type does not begin on an
  exhausted 100% scroll, and applies the same scoped recovery before the full preview audit.
  More generally, if a measured reveal drag cannot change the actual snapshot, the helper performs
  one directional native swipe and checks geometry again before failing. After identity removal,
  the root setup screen is outside a scroll collection: `identity-create` waits up to 30 seconds for
  actual enabled, hittable readiness without issuing a reveal swipe against the departing settings view.
  The iOS Settings shard runs the EN/RU Photos journeys from a fixture-published owner and
  waits for the Settings control after launch and restart. It also runs the download-policy
  restart test.
  The Photos journey scrolls to the loaded download-policy option after cache recovery and checks
  its selection and localized label before capturing evidence. It also checks the fully visible
  cache retention switch and App lock footer before running the native accessibility audit.
  At accessibility text sizes the retention caption is descriptive text above the native switch.
  At standard text sizes the caption and switch share the same action.
  Save limit and Clear cached originals use `DynamicCaption` body text with the system preferred
  font and intrinsic multiline sizing. Clear also uses a primary button tint to preserve the
  destructive role, and audit readiness requires the control to be enabled before measuring contrast.
  The cache section uses an explicit scalable, high-contrast header with the same opaque system
  grouped background as the form. Download-policy buttons use the native adaptive indigo foreground,
  which exceeds the text contrast threshold on white. Save limit and the persistent App lock action
  use high-contrast primary foregrounds. Clear uses a primary button tint to override the
  destructive role tint while preserving that role. Saved-limit and employer-notice captions
  use the native Form foreground and background. The native audit checks the two labels during Dynamic Type
  changes in English and Russian. Before the full audit, the English contrast probe compares the
  fully visible Always button with the cache viewport. The isolated Russian Dynamic Type probe
  records its callback frames and viewport. Moving between audit viewpoints uses visible geometry.
  The test keeps the cache hint fully visible so Clear and the explanatory text are not clipped
  by the persistent footer, then applies the full native audit with its original failure handling.
  Its `ios-screen-evidence-settings` artifact requires eleven original PNG and geometry pairs per
  locale. These show the cache budget and clear confirmation, three download policies, the Privacy
  pane, both activity-audience selections, the complete activity privacy explanation, and two
  views of Notifications showing the switch and the
  OS permission warning with its Allow action. The geometry receipts record the observed
  Accessibility Medium text size and current control frames, including the native
  Cancel action. The artifact records source, simulator binary and attachment hashes.
  If XCTest validation fails, the job still attempts to export captured files for diagnosis.
  It attempts both locale exports before validating the inventory. Acceptance requires a passed
  Settings job and the complete source-bound set.
  The initial-setup journey opens Settings before entering the invalid address. Its EN/RU
  attachments show the Settings hub, Account, local identity inventory, Appearance with the
  localized Language control, and About with the localized release version. At accessibility
  text sizes the iOS identity inventory uses its wrapping form heading and About displays
  the fixed update interval on its own line. The About smoke tests tap the localized
  problem-reporting action and check the fixed project issue URL at the platform opener
  boundary. The smoke fixtures capture the URL without launching a browser.
  The Main exporter also requires the localized identity-removal confirmation and its geometry.
  The test dismisses it with Keep ID.
  Receipts use the Dynamic Type size reported by the app. The linked-device
  journey adds EN/RU evidence of the device list before and after revocation, using the same
  Dynamic Type check. At accessibility sizes the iOS collection pager stacks its actions, and
  the linked-device journey checks their live vertical order in both locales.
  The Main shard also requires EN/RU PIN lock screenshots and geometry at Accessibility Medium.
  The tests wait for the localized lock screen after relaunch with a saved PIN,
  verify the Peer ID is hidden, and measure the title, PIN field, unlock and recovery controls.
  The linked-profile comparison allows the preview and save labels to wrap at accessibility
  text sizes, including the longer Russian labels.
  The Profile shard requires one passing case for each `ProfileUITests` ID in
  `apple_profile_inventory.py`. A runner regression checks that list against the Swift declarations.
  Unexpected and duplicate cases fail validation. The shard has no built-in XCTest retries. A
  RunningBoard assertion timeout during launch, or the recognized runner exit before test execution,
  permits one simulator reboot and one selection of the launch-failed and unstarted cases. Recovery
  uses the original 60-minute deadline and rejects actual assertions, a second launch failure, skipped
  cases and missing results. It retains the first log and result bundle under `launch-recovery/`, the
  retry at the original paths, and `profile-inventory.json` with the passing bundle for each case.
  **Why.** Repeating the Profile class can spend the remaining deadline on finished tests.
  Explicit case selection preserves those results, and disabling automatic XCTest retries keeps
  product assertions visible.
  The Profile shard exports EN/RU search recovery, draft editor, public preview and signed
  publication and populated profile photos screenshots to `ios-screen-evidence-profile`. Each
  localized evidence test supplies its screenshots and geometry from the bundle in which it passed.
  The signed publication test checks that the preparation counter is gone when the verified
  profile appears. Each receipt records current geometry
  and the Accessibility Medium setting observed by the app.
  The Search shard requires original EN/RU search form and result-row screenshots at
  Accessibility Medium. XCTest reads the applied text size from the form's Search button and
  independently from the result row before capturing each state. The employer filter stacks its label
  and selection at accessibility sizes to make the full selection readable. The shard records current
  geometry, source and binary hashes in
  `ios-screen-evidence-search`. The Chats, Conversations, Search and Settings shards
  install the app on their booted simulator before XCTest.
  Each install has a three-minute deadline. If the first install times out, the shard preserves
  its log, reboots, waits for boot readiness and installs once more. XCTest owns the app launch.
  Profile confirmation reads the nested switch and viewport from the same accessibility snapshot
  before tapping its measured center. Sticker import follows the hittable native Browse tab,
  local-storage row, app folder and TAR file as needed. Each transition waits for its next
  entry. The saved-pack row or unconfirmed status witnesses completion after file selection.
  Outside the Profile shard, the iOS shard or isolated test reboots the simulator and repeats the
  same selection once if every failure is XCTest's
  background assertion timeout, or if XCTest reports that the UI runner was killed during
  bootstrapping before any test case executed. This also applies when XCTest's internal retries
  return success after launch timeouts. The repeat shares the original deadline and goes through the
  usual flaky-test gate. The first log, result bundle and any RunningBoard diagnostics remain in
  `launch-recovery/`.
- `testSettingsHubSeparatesEveryCategoryFromIdentityData` checks all six native category links
  against the measured viewport and rejects identity and destructive controls in the root.
  It opens a characteristic control in each detail pane and checks that Account shows
  collection links without identity or device rows.
  Identity creation and device revocation check that the Account counts change when the list
  changes. Existing settings journeys open their production category first. Blocked and passed
  people open their count-bearing Privacy controls into scrolling detail forms.
  On iOS Privacy owns the collection sheet so recycling a form row leaves it open.
  The Chats shard's bilingual settings journey captures both activity audience choices at
  Accessibility Medium. The export requires a PNG and measured geometry for each choice.
  Sticker removal runs in the chat picker. The saved-profile collection test uses a signed
  sample from the local node so the Peer ID passes the same validation as an ordinary result.
- The iOS chat link destination tests start with the published-owner fixture on the local node
  in CI, then reply to a real chat request and check the rendered ASCII and Unicode host names.
  They reopen the thread and wait for the keyboard to disappear and the host label to return
  before measuring and capturing it.
  The dedicated publication tests exercise draft save and both consent controls.
- The iOS chat notice about a contact's new device wraps at the available width. Review both
  Accessibility Medium originals through the instruction to compare the safety number and
  check that the acknowledgement action is still visible.
- iOS identity settings show the registry inventory when the selected key is unreadable, provided
  the inventory itself loads. If the removal review or visibility read fails, removal stays disabled.
- iOS invitation completion updates only the opening that admitted it. Leaving the screen or
  changing the owner retires that opening and clears its busy state.
  On failure, download `ios-failure-summary` or `ios-failure-summary-chats` for the XCTest
  summary, available per-test outcomes in `tests.json`, Swift assertion locations and up to 30
  events per failed attempt, including
  launch errors without a Swift source location and reports from isolated test subdirectories.
  `loopback-transition.json` records the last fixed-name checkpoint from the current XCTest case.
  It distinguishes waiting for a compatible node, keyboard dismissal and Continue. A timeout can
  leave the final checkpoint at `start`. The report retains the final checkpoint from the last
  failed case separately, even if a later case starts.
  If the mandatory per-test export exceeds 30 seconds, CI retries the completed result bundle
  once with a 90-second deadline. A second timeout or a tool error fails verification.
  Failed UI control waits and scrolls attach the screen and accessibility hierarchy to
  the XCTest result. Every iOS inventory exports only failure-associated PNG/TXT attachments to
  `attachments/failures/` with a test-ID manifest. This best-effort export runs on success and failure,
  never replaces the test result, and is uploaded as `ios-screen-evidence-<shard>` for every UI shard.
  After a Main or Search XCTest failure, CI also attempts the shard’s regular screenshot exports.
  Main attempts the setup, linked-device and app-lock exports independently so one missing group
  does not prevent the others from being retained for diagnosis. Bilingual exporters attempt
  both locales before validating either set of captures.
  A failed positive Safety QR assertion reports Vision observation counts
  and binary payload matches for both the generated code and the prepared PNG. The generated
  image uses the shared binary QR encoder and includes an opaque white quiet zone. `SafetyQRTests`
  compares the rendered pixels against the shared matrix and checks the four-module border. On the iOS
  simulator Vision requests use the CPU where the barcode compute stage supports it. An empty
  result or a Vision execution error retries with revision 1. Both paths require exactly one
  matching binary payload. `ChatsUITests.testVerifiedMarkUpdatesChatListAndCanBeRemoved`
  uses a real matched peer and the production confirm/unverify actions, checking the profile, open-chat
  heading and chat-list row. `testRealDevicePublicationRaisesOneNoticeAndClearsTheMark` releases the
  peer only after confirmation; the peer publishes a real additional signed device certificate and
  owner binding through `ChatSession`, then the UI checks the cleared mark, the notice and its
  once-only acknowledgement. The native `chats::verification` tests cover current-profile admission,
  wrong/stale owners, durable new-device state and acknowledgement.
  The job log prints only failures and the
  first line of a multi-line `app.debugDescription`; the
  element tree is in `tests.log` of the `apple-<platform>` artifact. CI retains the reports and
  excludes Xcode DerivedData. Fetch a single log with `python3 -I -B tools/scripts/artifact-member.py
  <run> apple-ios build/ai/DIR tests.log flaky.log`, which sends HTTP range requests through
  `gh api`; `DIR/names.txt` then lists every member.
  The isolated first-run receive test verifies the entered bootstrap address and waits for a
  compatible-node result before activating the network. Simulator launch recovery shares the
  main shard's XCTest deadline. The step captures the last ten minutes of simulator fixture logs.
Legacy Search Hide confirmation and queued captures pair each PNG with measured geometry
and the effective accessibility-medium Dynamic Type value. When the main iOS suite fails,
CI attempts to export the legacy Hide screenshots that
were captured before the failure and preserves the original test failure.
The iOS received-view test waits for the incoming row and then for its profile details.
The dedicated screen shows the list directly under its navigation title.
The loaded row remains actionable during a background refresh while it belongs to the current
profile and is still present in the displayed results.
The receive form keeps one view container mounted across invitation transitions so that
changing its rows does not retire the opening that owns the native invitation.
- A macOS `Form` does not scroll on its own, and a tall one runs off the top of the window. Use
  `ScrollingForm`. CI crashes the macOS app now and then on "more Layout Window passes than there
  are views in the window": a cursor hit test in the display cycle updates SwiftUI's
  `HostingScrollView` under the pointer, which resizes again, right after the setup's Continue.
  A fixed `TextEditor` height did not stop it; the cause is still open. A grouped `Form` on macOS
  13+ is no way out: there a click on the network form's Check connection did nothing, and every
  UI test through setup failed. With the pointer parked on the status bar after Continue the crash
  stayed away, so the network form, under the pointer at that moment, is a plain `Form` now
  (no crash in the three CI runs after it).
- All links of the start screen share one `selection`. On a macOS sidebar a link held active by its
  own flag keeps the detail pane, so no other link can replace it.
- On macOS 12 a `NavigationLink` inside the detail column replaces it with no back button, so
  sub-pages there are state with an explicit Back, and a link to a page the sidebar already has
  (the network form from settings or search, the profile after Continue) selects that sidebar
  entry. A list picked from inside a form (the country list) is a sheet with its own field and
  Cancel: a sheet has no toolbar, which is where `.searchable` puts its field on macOS. On iOS,
  `.task` on a root row is cancelled when a page is pushed, so polling lives on the root
  `NavigationView`.
- `.task` on a `Section` is unreliable; put it on the first row. Buttons inside an iOS form row
  need `.buttonStyle(.borderless)`, or one tap fires all of them.
- `TextField` inside `.alert` needs iOS 16 and macOS 13, so rename screens are sheets.
- Keys: `Text("key")` literals must be in `Localizable.xcstrings`, and interpolation looks up a
  `%@` key, so concatenate instead. `Button(cond ? "a" : "b")` needs `LocalizedStringKey(...)`.
- `.alert` and `confirmationDialog` on macOS are window sheets: `app.sheets.buttons["Label"]`,
  against `app.buttons["Label"].firstMatch` on iOS. A switch value is the String `"0"` or `"1"` on
  iOS and an `Int` on `app.checkBoxes[id]` on macOS. `.textSelection(.enabled)` text may appear in
  `value` instead of `label`.
- An `accessibilityIdentifier` on a form can overwrite its children's; add
  `.accessibilityElement(children: .contain)`.
- Use the `reveal` and `flip` helpers in `UITests/Reveal.swift` for off-screen elements.
  `isHittable` is true for a row under the iOS navigation bar or past the form's end above the
  App lock button and the keyboard. Editable controls require their current bounds within that
  visible area; ordinary controls retain native hit-test readiness. A virtual form row can be
  absent until scrolling: reveal it before waiting on its state. `reveal` snapshots only existing
  targets and uses the snapshot identifier in failure diagnostics, so reporting an absent row
  does not trigger another unresolved native query. It plans completed drags from current fully
  visible labels or buttons outside editable subtrees, then re-reads viewport/anchor geometry.
  Missing safe anchors, repeated geometry and transitions with no scroll progress fail explicitly;
  each successful move starts a fresh failure deadline.

## Android contact safety

`ContactSafetyStateTests` checks that reading a code is passive, a device change blocks
confirmation until acknowledged, and cancellation prevents a retired opening from publishing a
late result. Native acceptance must exercise a matching, foreign and malformed selected image
without changing the persisted mark, explicit confirmation through JNI, removal of verification,
and a device-change notice in the profile, chat and list. The verification journey waits
for the sent message and for the focused Activity to report hidden keyboard insets. It
then observes the match card inserted by the profile's likes read and any expected verified or
new-device mark inserted by the safety read before scrolling to and pressing the safety action.
A route or status timeout records
the current Compose semantics. Visual acceptance uses the native runtime in both supported
languages. The prototype alone supplies reference states. `ContactSafetyImageTests` renders the shared QR
matrices as PNG images and exercises the production Android decoder and JNI classifier for matching,
foreign, malformed and multiple-code files. The foreign-image fixture uses the same contact with a
different local ID. The Android screen asks the user to check both IDs when the pair does not match.
`SafetyCopyClipboardTests` confirms the copy in the
production Compose dialog, checks Android's sensitive flag and exercises the scheduled expiry
against the actual clipboard. It checks that expiry clears the original and preserves a
replacement with identical text. The app writes the documented sensitive extra by key on all
supported APIs. The test drives the scheduled callback on the main thread.

## Cold-start measurement contract (D6)

Use Release builds of the Android, iOS and macOS clients. Prepare the fixed fixture with an
existing local identity and keep that fixture consistent across the series and its baseline.
Record the source and build identity, runner and runtime with the samples.

Confirm that the app process has terminated before each launch. Run one excluded warm-up,
then nine measured cold launches for each baseline or candidate series on each platform.
Measure elapsed milliseconds from process start until the main screen is rendered and its
readiness is observable. Record first-frame timing as a diagnostic only.

Use the median of the nine measured launches. The budget passes at or below 110% of the
reviewed baseline for the same configuration. `tools/scripts/check-startup-budget.py` compares
the exact report source and candidate build digest with the requested builds. It checks the
reviewed baseline report digest, common runner/runtime/profile/fixture, and one excluded warm-up
followed by nine measured starts. Each sample records process-termination evidence and start
and rendered-readiness timestamps in the same trace clock. The comparison uses nanoseconds
and reports both medians. Platform collectors produce candidate reports; reviewed measurements
remain pending.

### Android emulator lane

Use a fixed KVM emulator profile on GitHub Actions with the system image, ABI and tool versions
pinned. Measure the reviewed baseline Release build and the candidate Release build on the same
runner, with the same emulator configuration, fixture and reset sequence. Each build has its own
excluded warm-up and nine measured launches. Use the baseline median measured on that runner
for the 110% comparison.

The result measures relative regressions on the specified emulator. Physical-device launch
performance is outside this lane. The Android collector uses a separate `com.android.test` Macrobenchmark module and pinned
dependencies. The build suite signs separate startup copies of the Release app and benchmark APK
with the existing debug key, then the API 31 UI suite runs them after its ordinary tests. A fresh
fixture skips the app lock, creates a local identity and connects the loopback node. One warm-up
and nine `StartupMode.COLD` launches follow. The app records process start only for the measurement
intent extra; the benchmark observes `app-ready` and launch return on the same device
`SystemClock`. `cold-start-android.json` binds those samples to the installed signed Release APK,
checkout, runner, emulator image and runtime. Dependency verification and native CI remain
pending. Only the Macrobenchmark `EMULATOR` environment warning may be suppressed in this lane.

### iOS simulator lane

The `native - ios build` job packages separate Release test products for the
`native - ios startup` job. The XCTest collector creates an existing local identity in a fresh
simulator app container with a compatible loopback node, terminates that preparation process, then
records one excluded warm-up and nine measured cold launches. The simulator app reads its actual
process start through the public `proc_pid_rusage` C API and exposes it only for the measurement
launch argument through a test-only accessibility element. XCTest reads that value after `app-ready`
and records Mach timestamps on the same clock for first-frame observation and rendered readiness.
Launch-return time is retained only as a first-frame observation diagnostic. Every launch waits for confirmed process termination before the
next one. The runner binds the samples to the checkout SHA, Release application binary SHA-256,
runner name, simulator runtime and the fixed fixture recipe in `cold-start-ios.json`. This collector
is subject to native CI; the reviewed baseline and budget comparison are still planned.

### macOS lane

The `native - macos` job builds a separate Release UI-smoke bundle after the existing Debug suite.
The collector prepares an existing local identity and compatible loopback node through the shared
Desktop fixture, then performs one excluded warm-up and nine cold `launch:connected` runs. Python
`ctypes` reads process start from XNU `proc_pidinfo`; Page Load Finished is a diagnostic event and
`UI_SMOKE_PASS` with a visible native window marks rendered readiness. `cold-start-macos.json`
binds the samples to the checkout, Release executable, runner and macOS runtime. Native CI and the
reviewed baseline are still pending.

### Why

Rendered main-screen readiness measures when the client presents the destination for an
existing account. First frame helps locate rendering delays. The median limits the
effect of a single slow launch while keeping the series to nine measured launches. Measuring
both Android builds on one runner limits variation between hosted machines.

Measured baselines are planned. Existing native launch readiness
tests continue to check that the app reaches its expected screen.

## Not covered

- UI coverage (JaCoCo, Xcode coverage) is not collected; see
  [Coverage policy](README.md#ui--platform-coverage).
- The Android emulator runs with `-accel off`, without KVM, unless `DYAPP_KVM=1` is set; CI
  sets it.
- Product-level UI flows (onboarding, profiles, matching, messaging) have no tests yet.
- Desktop window and tray behaviour
  ([state table](../design/v0.0.1-client-screens.md#desktop-window-and-tray)) needs a real
  session: in Docker the tray host is `fake-tray.py`, which clicks the menu over D-Bus, and on
  Windows `windows-tray.py` posts the icon's messages instead of clicking the taskbar, so real
  panels, display changes and the macOS Dock are checked by hand on each OS.
  The Linux tray smoke subscribes to D-Bus readiness and checks that toggling the preference
  off and on in the same process changes a single watched StatusNotifier item from Active to
  Passive and back to Active. Linux keeps the object registered because Ayatana can keep the
  old object exported after the application drops its tray handle. Repeat the sequence on a
  real XFCE/X11 panel and confirm that the icon disappears and reappears.

## Desktop UI and prototype implementation checks

- The Android prototype imports the desktop prototype `STRINGS` before its local overrides.
  Shared key splits or renames must update both HTML consumers. Native catalogue editing follows
  the [shared source contract](../development/translations.md); prototype overrides remain separate.
- Before changing the desktop prototype or any client screen, re-check the changed states and
  their neighbours against Nielsen's 10 heuristics and record the findings, as described in the
  [desktop heuristic review](../design/desktop-heuristics.md#when-to-review). No change ships
  with an open finding of any severity (1-4) unless the maintainer accepted it as an exception.
- After changing the desktop prototype or its screenshot helpers, run `make ui-prototype` or
  launch the manual `prototype-review` workflow. Ordinary push/PR CI does not capture prototypes;
  the manual workflow retains current full-matrix evidence and provenance for review. The
  heuristic review remains a delivery prerequisite.
- Desktop page: the generated main-webview capability allows the listed application commands.
  Native smoke checks an allowed command, a registered command excluded from the list and an
  oversized fixed-width revision. It checks that `window.__TAURI__` is absent, then verifies
  that an injected replacement cannot affect calls through the module or widen native access.
  `DesktopIpcAclTests` requires `freezePrototype` and explicitly disabled devtools for each
  configured window on all three desktop targets. It also checks the shell manifests for direct
  activation of the Tauri devtools feature. The shipped UI check covers direct HTML parsing,
  code evaluation and inline frame documents declared through `srcdoc`. Native smoke checks that markup in a message,
  a public name and a private note stays literal text in their rendered views.
  Rust reaches the page through `webview.eval`, and the CSP blocks `data:`
  and `blob:` images, so draw through `createImageBitmap` and a canvas. UI dependencies use
  native ES-module imports; do not expose application names on `window`. The entry module routes
  Rust-dispatched DOM notifications to the relevant controller.
  `criteria-axe.js` is also injected independently by `tests/scripts/prototype-shots.py`;
  keep its event-readiness helpers available without the native smoke's `guards.js` or `common.js`.
  Add a new `clients/desktop/ui-tests/*.js` to the ordered list in `ui-tests/mod.rs`. Modules
  under `clients/desktop/chats/` need an explicit `#[path]`. `make fmt` checks native desktop
  modules too; `make fmt-write` applies formatting in the Docker container.
  Label readonly code with `dl`/`dt`/`dd`: the implicit code role cannot use `aria-labelledby`,
  and Biome requires semantic elements instead of a generic `div role="group"`.

Desktop smoke scripts are embedded by `clients/desktop/ui-tests/mod.rs`; add a new helper to
that inventory and expose it through `smoke`. Native asset URLs serve production `ui/`, so an
HTTP-only dynamic import of `../ui-tests/...` does not prove native smoke availability. Web
unused checks deliberately validate imports against the shipped asset root.
The Desktop prototype runner calibrates the reduced-motion audit before capturing screens. It
disables GTK animations, requires WebKit to report reduced motion, and verifies that the audit
accepts a static page and rejects a running animation. It restores the original GTK setting before
capture. A missing media preference or failed calibration fails the run. The capture log records
the WebKit version and container memory counters at startup, on a phase deadline and on a WebKit
process termination. It also records available shared memory and the number of saved screenshots.
The exit observer reports the Linux child exit kind and status when it can read them without
consuming GLib's wait status. A child already reaped by GLib is reported as missing evidence.

Shared accessibility helpers need both native `SCRIPTS` registration and prototype `CRITERIA`
registration. Prototype-only calibration modules are imported by the Python keyboard-fixture
runner, with a fresh completion deadline per case; its audit bridge is test-only.
Bind DOM-node identity before asynchronous audit rechecks: the same selector may name a replacement.
WebKit2 GTK3 overrides `Gtk.Widget.get_settings()` with a non-null `WebKit2.Settings` result.
Its consumed typing contract uses a call-site cast to the WebKit settings protocol; declaring that
incompatible return type as a subclass override fails strict mypy. Keep `set_zoom_level` on WebView.
GTK snapshot and focus-pixel audits need the GI Cairo foreign converter (`python3-gi-cairo`) in
addition to `python3-gi`; the prototype image includes both. Use its manual CI capture for complete
evidence, and retain full-document snapshots when content extends beyond the viewport. Changing
only PNG serialization leaves the keyboard audit's snapshot conversion unresolved.
Prototype services use Compose `init: true` for signal forwarding and child reaping; Xvfb stderr
is retained in the bounded check log. Manual capture CI requires a small canonical snapshot pass
before the full matrix, so display/Python startup failures do not consume its entire job budget.

Android prototype capture validates layout and browser fixtures; it does not run the desktop-only
criteria audit. Keep native runtime and full screen review as separate acceptance evidence.

Desktop code values and the Android prototype use `ui/identifiers.js`. It inserts WBR nodes,
never whitespace, so textContent/copy contracts stay raw. Install one observer for the document,
or use disjoint scopes: overlapping instances can repeatedly replace each other's cached nodes.
The observer watches only text/child changes and disconnects while formatting to avoid its own edits.

Prototype collection fixtures call `installCollections(strings, names)` once after localisation.
The default installs all four desktop collections; Android passes its three explicit collection names.
Reuse original row nodes and the shared refresh epoch checks so dialog handlers and view ownership survive paging.

Prototype proof manifests must bind the served URL to the mounted asset path: the standard Android
runner uses `/assets/android/prototype`, while paired probes may use `/assets/baseline/android/prototype`.
Valid PNG files and source hashes alone cannot distinguish a real screen from an HTTP error page;
require the requested document's initialisation marker before measuring or accepting captures.

Main-world WebKit UserScript probes need a private function scope: top-level declarations can
collide with the page's own bindings. Resolve injected dynamic imports against `location.href`;
the injected script itself may have no usable module URL.
Transport probe JSON through script-message or evaluation-completion callbacks: WebKit can truncate
long document titles. A decode error must fail the phase immediately, rather than leave it waiting
for an unrelated completion deadline.

Dialog `close()` clears `open` before its queued close event updates other visibility state.
Tests must await close completion before reopening and require open plus visible readiness.
WebKit can retain nonzero client rectangles for descendants of closed `details`. Check the closed
ancestor's disclosure state before treating geometry as visibility; separately open the disclosure
and await real focus/hit-test readiness, then restore it. Longer deadlines do not expose hidden controls.
Close handlers must check the current open state before hiding a modal: an older queued event can
otherwise hide a newer opening. Use callbacks with transition deadlines rather than sleeps.

A file chooser owns its input element and the opening that created it. Replace the hidden input
for each chooser and capture its view in that element's change listener; a mutable global owner
can otherwise admit an old selection into a reopened manager. Tests can intercept only the chooser
click default, then assign real File/DataTransfer files and dispatch change through the real listener.

Paginated identity actions retain the stable references from `ui/elements.js`: the removal button
can be detached with its old row. Collection rendering must hide that reference directly; a later
current-identity row reattaches it. Document lookup during paging fails while it is detached.
Refresh reads also need a per-read sequence guard in addition to identity generation.

Desktop photo/cache rendering lives in `ui/chat-photos.js`; message-row rendering lives in
`ui/chat-message.js`. Own and peer avatars use `setAvatarPhoto`: keep fallback letters in a hidden
span only while a decoded canvas is present, then restore them on removal or decode failure.
Do not hide real contrast findings globally to compensate for covered fallback text.
The native ES-module entry is `ui/entry.js`; dependencies use imports, not
script order or page globals. Shared identity/chat state, clipboard/place helpers and DOM refs
have independent modules so controller cycles do not read uninitialized imports.
Unchanged chat render inputs preserve mounted rows and their original message objects:
Edit/Delete use reference membership guards. Include identity, peer, displayed name, full history
and call-function identity in reuse checks, and reset them on leaving or closing the chat.
Media selectors and in-memory keys retain group, author and logical ID: catalogued groups may
contain equal author/ID pairs with distinct originals. Forward the existing history group through IPC.
Incoming chat-original validation uses the sealed wire budget, not the smaller composer output
budget. Unspecified descriptor dimensions are valid on the generic wire; share original snapshots
and cache/completion validation from `attachment::original` rather than duplicating adapter checks.
A same-peer background read keeps the existing composer active until refreshed policy changes it;
disabling it first can blur a textarea during typing. A different-peer open follows closeChat's
draft-clearing policy, including direct navigation after Forward.

Profile form element builders live in the ES module `ui/profile-form.js`, imported by `app.js`
before startup completes. They import locale and field helpers explicitly and read draft data
only when the identity-guarded profile load calls them. `ui/profile-fields.js` owns scale metadata;
`ui/peer-labels.js` owns known peers. Add peers through its API instead of assigning controller
globals. Desktop Settings list/refresh controllers live in `ui/settings.js` and import helpers
explicitly. Native smoke uses a feature-only local interface in `ui-tests/interface.js`; do not
restore page globals to expose module state. Rust UI notifications use the entry module's DOM
event bridge. Keep modules below the per-file line limit.

Desktop search result objects can be reused after Back and reopening a profile. Async UI
callbacks must capture the per-opening view object plus identity generation; comparing only
the result object or Peer ID admits old responses. Invalidate initial state reads once a local
action starts, and keep busy guards on that view so old completions cannot unlock a new one.

Disabling a focused native button can release focus immediately. Capture focus before setting
busy controls, then restore it to a remaining action when pagination hides the old control.
WebKit can also retain focus on a disabled button until hidden layout is applied: recovery must
handle that element as well as the body, while preserving focus the user moved elsewhere.
A lightweight DOM stub may miss this behavior; run the same smoke in the prepared WebKit
prototype image with mocked IPC when testing focus or native disclosure events.
A hash-only WebKit navigation is same-document and does not fire `load`. A probe
that needs a fresh prototype document must use a distinct query URL and await load;
otherwise observe the actual same-document transition. For probes that scroll controls into
view, omit a redundant fragment when the page already defaults to the required screen:
WebKit's pending fragment navigation can override that scroll after load. Check current
viewport geometry before sampling paint. Native paste checks await input completion rather
than treating the paste command's return as success.

## Troubleshooting

Linux unit/smoke stages, the standalone desktop smoke CLI, the Ubuntu release-tarball
smoke and Windows Cargo checks use mapped concise output. The Ubuntu tarball job explicitly installs
AT-SPI, the AT-SPI and WebKit GTK typelibs, and `xdotool` for the shared native accessibility
fixture and production launch check. Native Linux/Windows CI archives full logs from
`build/platform-check-output`; JSON unit manifests and desktop result
files keep their existing roles. If the Linux test binary fails to compile, the script prints up
to eight compiler errors from its JSON manifest into the mapped failure output. Linux CI also
archives native Clippy JSON, stderr and its complexity report. Desktop smoke failure markers
preserve up to 8192 characters on one line, including the underlying axe checks. Desktop failures
include only the failed app invocation output, so the expected `--break-ui` rejection is not
mistaken for a regression. Prepared Rust unit binaries retain their actual failure exit code
(including 101) and reject empty inventories. Add `--raw` to `linux-test.sh`,
`desktop-smoke.py` or `run-cargo-unit-binaries.py` for direct diagnostic mode. A desktop page
check that does not finish in 100 s fails with its own name, so a stub that never answers is
not reported only as a process timeout; the two `add` cases allow 300 s for the whole step.

Apple hosted tests and core builds also use mapped results, with raw logs in the
native artifacts. A failed or timed-out native command reports its last 4 KiB and
the runner allows 30 seconds to summarize an available XCTest result bundle and
60 seconds per simulator log query so diagnostics leave time for artifact upload.
`apple-test-in-ci.sh` keeps its exit-2 rejection outside approved
CI; the Python frontend likewise refuses local execution. `--raw` selects direct
diagnostic output for these Apple entry points. Existing SDK-free command-plan
tests use raw mode; actual native builds/tests run only in the approved CI.
Android unit/UI work remains enclosed by Docker capture; the emulator itself is
a streaming service, not a finite quiet check. CI captures Compose service logs
and copies the Android reports through the retained unit-test container
using `export-ui-reports.py` (`--directory PATH` selects a different destination).
Unique directories under `build/platform-reports`
retain XML/JSON, screenshots and validator logs without deleting earlier exports.
Missing containers and empty copies fail. The `android-check-output` artifact
contains those reports and `build/platform-check-output` raw logs.

- **Emulator never healthy:** software emulation boot can take many minutes; the health check
  allows ~30 min. Look at the `android-emulator` container logs.
- **`OK (n tests)` with n < 3 rejected:** a test class was dropped or filtered; the checker requires
  the full instrumented inventory.
- **`Empty unit suite` (Linux):** a test binary in `build/unit-build.json` lists no tests; rebuild the
  image after changing tests (`ui-test.sh prepare`), since the inventory is created at image build.
- **Stale results after code changes:** the Linux and Android suites build from the mounted
  checkout; other images copy their sources at build time, so rerun `prepare` for them.

## Android periodic mail in Doze and App Standby

Dispatch `android-mail-idle.yml` on main with the completed `ci.yml` Android package producer
for the same commit. Both jobs use those exact APKs, daemon and external synthetic peer binary.
Each job creates its own isolated API 31 Google APIs emulator and restores its network, battery
and idle controls. The setup records the guest build fingerprint, API level and enabled state of
deep Doze and App Standby before preparing any mail. The default AOSP image disables these
policies. The Google APIs image is installed only for the periodic-mail jobs.
Android NetworkMonitor validates the emulator using a local HTTP 204 probe over ADB reverse.
The runner renews the probe URL's guest-clock expiry within Android's ten-minute limit while
waiting for the scheduler and removes the reverse mapping on exit.
Preparation uses the real host peer to submit one message, records its ID and checks it is absent
from the Android store. The runner then observes the production persisted 15-minute mail job
through its scheduled window with Doze or App Standby active. The runner enters the policy before
validating Wi-Fi, then requires the probe receipt and validated guest network both at entry and
when the job is due. App Standby may defer connectivity and roll the job into another periodic
window without running it; the runner accepts that rollover only with no job history while the
policy remains held. After releasing the OS policy it requires exactly one natural periodic start
and stop in JobScheduler history. A separate native readback confirms the same message was
committed once. No Activity starts and no job is forced during the scheduler observation.

The production registration gives JobScheduler a full-interval flex window. As soon as validated
connectivity becomes available, Android can run the first job within that window. Activating the
idle policy after validating the network would race with the first execution.

## Regenerate the README illustrations

Run the capture command after the native fixtures and workflows are on `main`. It
needs an authenticated GitHub CLI with permission to dispatch Actions workflows,
plus Python and Pillow with WebP support.

```bash
python3 -B tools/scripts/capture-readme.py --repo abbat/dyapp --output build/readme-capture
```

The command starts a capture-only CI run for Linux Desktop and the Android APK build. It checks
job status at ten-minute intervals and waits for both producers and the `README capture` summary
before reusing the APK in the Android visual workflow. The producer source SHA must match both
capture inventories. The four locale and
screen pairs and their digest manifest go in `illustrations/` under the new
output directory. Review the rendered files before updating the README.

The README compositor takes the Desktop receipt directory and both validated Android frame
directories for one source SHA. It verifies the complete inputs and emits four WebP illustrations
and a manifest with input and output digests. With Python 3 and Pillow with WebP support, run:

```bash
python3 -B tools/scripts/compose-readme-captures.py --source "$SOURCE_SHA" \
  --desktop "$DESKTOP_FRAMES" --android-360 "$ANDROID_360_FRAMES" \
  --android-412 "$ANDROID_412_FRAMES" --output build/readme-showcase
```

Use a new output directory. Verify the four WebP files against their source and exact capture
manifest before staging them as versioned GitHub Release assets.

```bash
python3 -B tools/scripts/compose-readme-captures.py --source "$SOURCE_SHA" \
  --verify-illustrations build/readme-showcase
```

For release staging, dispatch the Android README visual suite while `main` still points at
the capture producer SHA. Its bundle job reuses the already validated 360dp and 412dp
frames and exact Linux receipt, decodes all four WebPs and attests the resulting files
and manifest. The tagged release checks the main workflow's source and attestations;
a manual release rehearsal enables the same check with `readme_bundle=true`.

Record the versioned download URLs and the GitHub asset digests when the release is available.
Versioned assets remain available after Actions artifacts expire. Review all four embedded
images on GitHub before accepting them in the README.

The Linux producer uses a fresh file-backed test ID per language and records the
source SHA, executable digest and eight frame digests in `readme-shots-*/receipt.json`.
The regular Android instrumentation excludes `ReadmeVisualTests`. The Android visual job
selects it explicitly from the exact producer's APKs. The capture container and SystemUI
emulator mount the standalone instrumentation checker and its shared check runner from
the same read-only workflow checkout. Check receipts go in the writable visual runtime
mount on both services.
It verifies four light-theme, normal-font frames per width and publishes them with
their manifest under `readme-frames/` in each visual artifact.
