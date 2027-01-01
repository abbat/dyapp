# Mobile screens

The Android prototype follows the category hub in
[desktop screens](desktop-screens.md#settings-and-removal), with separate collection screens,
immediate switches, a catalogue-driven language picker and a numeric media-cache budget.
Native Android implements the category hub, download/cache controls and a wrapping, scrollable
language-choice dialog. Identity, blocked and passed collections use common-core bounded search
and paging. The native language adapter reads
only the app-owned `res/xml/app_languages.xml` registry, whose tags must match own translation
resources in CI; dependency and generated pseudo-locales are not advertised. Saved legacy EN/RU
names match tags without case sensitivity; missing/removed choices fall back to system without
rewriting preferences. Appearance lists every registered catalogue by its autonym plus system
default; Cancel/Back do not write, unchanged selection does not recreate, and a deliberate new
selection persists its tag and recreates the Activity on the same saved Settings route. Window-focus
signals control initial/return focus; retired dialog openings or owners cannot apply choices.
The Android bundle keeps all language resources together so the picker works offline. The locale
adapter suppresses the lint diagnostic at the call site because the bundle already disables
language splits.

The Android theme paints the system-bar background and consumes safe-drawing insets at the
root surface. Nested scaffolds receive the consumed insets. Keep system-bar padding at the root
and match status and navigation icon contrast to the selected light or dark theme.

Android acknowledges committed identity persistence uncertainty in a scrollable, localized dialog
on the resulting route. Its only action continues without repeating or rolling back the change;
a fresh result owns a fresh acknowledgement. `identity-durability-dialog` mirrors this state in the
static prototype over the selected profile. Native storage decisions stay in the common core.
Apple clients show the localized warning and acknowledgement above navigation. The storage detail
signals that the warning is needed, while the message tells people what to check after restarting.

iOS identity settings read the shared originals-cache retention, exact MiB budget and measured
usage. The core decides when a change needs confirmation. An uncertain write disables the controls
until an authoritative refresh succeeds, while preserving the budget draft.

Android chat attachments now use core-ordered mixed history. Photo metadata remains
visible while stranger previews are blurred; Show preview reveals only the preview,
and Download photo explicitly requests the original. Open conversations apply core
auto-download permission again after network changes. Loading disables repeat taps;
missing originals and retryable errors have separate messages. Layout uses clamped
claims until a bounded original supplies real dimensions. The last-day retention
hint is approximate and does not prevent opening a kept copy. Photos settings expose the shared
three-choice download policy; these native states are not in the static prototype.
Sending is now available in open chats through a system picker and explicit preview
confirmation. Refused uploads retain prepared bytes for retry; queued sends clear
them. Picker composition is keyed by identity and destination chat.
Sticker rows render core-validated first-frame pixels with preserved aspect and an accessible
localized emoji/pack label. Core decides automatic retrieval; explicit image loading can retry
on-tap, unavailable or failed results. The presentation is keyed by the actual opened identity,
peer and full immutable message selection; retired requests and callbacks cannot update a successor.
Settings → Photos opens the shared saved-pack dialog. It reads bounded core pages, shows exact
byte accounting and unreadable entries, imports an explicitly chosen TAR within the native byte
budget and confirms removal against a selectable full PackID. Cancel/back preserve saved data;
failed or uncertain changes require authoritative readback. Each manager opening owns its picker
registration/ticket, so late results and reads cannot import through another opening or identity.
Received sticker rows render the core-projected Request/Retry/Fresh/Stop waiting controls and
open the same saved-pack manager. Status refresh follows mailbox revisions and manager closure;
failed/uncertain applications require readback before another mutation. The composer picker opens
native saved-pack and recent pages, keeps their cursors and thumbnail proportions, and sends one
selected sticker without changing the text/edit draft. Cancel returns to the composer; Manage
returns to a fresh picker opening after the saved-pack dialog closes. An own sticker's long-press
menu offers only Delete, with explicit confirmation and the shared copy-preservation warning.
Native selection retains the full author/group/ID; old confirmations cannot delete through another
opening or identity. A committed result blocks repeats even before a history refresh succeeds.

The Android profile-draft adapter carries optional canonical interests through JNI: an absent
edit preserves stored tags, an explicit empty list clears them, and loaded drafts expose the
stored list. The native editors allow adding and removing individual items. The shared core
validates and canonicalizes a pasted multiline list as one addition. Removing every item clears
the list after save. Untouched tags remain unmentioned on unrelated saves. A late save retains
newer input and updates the accepted
baseline so a subsequent explicit undo is persisted. Fetched profiles and the saved publication
preview display all canonical tags in their original order, separated by semicolons like Linux;
an interest-only profile does not show the empty-profile fallback. Rendered/native editor
acceptance remains open. Search offers a single exact-interest input only when the reached
nodes advertise field 19. The shared FFI search adapter excludes the active Peer ID along with
blocked and passed peers from fetched and cached results; sampling and direct profile opening are
unchanged. Raw text survives a later hidden-field sample without contributing
conditions while hidden. The checked common parser canonicalizes valid input and refuses the
whole query for invalid offered text; the error asks for field correction rather than a retry.
Search captures native conditions, employer choice and the offered mutual toggle together at UI
admission, before waiting for backend readiness. Later edits cannot change that admitted request.
The iOS employer picker offers Any, Same and Exclude. Its notice explains that filtering runs on
this device after verification and that colleagues can still find a profile that names a company.
The keyboard's Done action dismisses the company editor while retaining the filter text.
Android interests and excluded companies share wrapping `DismissibleTags` with 8dp group gaps, a decorative
trailing cross and a minimum 48dp close target. The complete value remains visible and every close action has
a localized value-specific description. Interest removal restores the interest input focus; company removal
restores the company editor focus.
Android public-name presentations use `ContactLabel`: shield-check/question replaces visible Verified/Not
verified prose, while one accessibility node exposes the complete localized name/meaning/short-ID text. Chat
headers and lists, Saved profiles, forward targets and share choices share this renderer. Local names and
short-ID fallback stay unmarked; plain `contactLabel` remains for confirmations and string-only previews.
iOS `ContactLabel` applies the same shield-check/question mapping in chat rows/headers, Saved profiles, People
settings and forward/share targets. One accessibility element uses the existing full localized plain label, so
VoiceOver receives name, personal verification meaning and short ID once while the SF Symbol stays decorative.
Android own messages use compact delivery/read markers with the shared clock/check/device/double-check
mapping and full localized `contentDescription`. `chat-delivery-pending`,
`chat-delivery-nodeAccepted`, `chat-delivery-deviceReceived` and `chat-delivery-read` expose the
state to accessibility and regressions. Edited or deleted rows never claim Read.
Android chat history builds flat presentation rows without changing stored order or message IDs. Consecutive
same-author text, photo and sticker items within 15 minutes and one local day share a group with compact
spacing; author changes, out-of-order or over-window timestamps, null times and local-day changes start a new
group. Non-null days receive localized medium-date separators, while in-day metadata uses locale-aware short
time and null timestamps remain absent. Stable type/group/author/message keys keep every message as its own
`LazyColumn` item, and latest-message scrolling targets the last presentation row.
iOS own messages use the same four-state marker contract through scalable SF Symbols. A single accessibility
element exposes `chat-delivery-pending`, `chat-delivery-nodeAccepted`, `chat-delivery-deviceReceived` or
`chat-delivery-read` with the full localized label. Edited/read falls back to the actual delivery state;
deleted/read and received messages expose no marker.
iOS uses the same presentation-only grouping rule through flat `Identifiable` day/message rows. Each original
text/photo/sticker row keeps a type/group/author/message ID, compact spacing separates groups, localized
abbreviated dates introduce each non-null local day, and bubble metadata uses locale-aware short time. Null
timestamps create no date and break grouping. `ScrollViewReader` targets the actual last presentation row.

Android uses the same four reaction states in a long-press bottom sheet. The six choices have 48 px
touch targets, Add/Remove localized names and independent active states. The aggregate row keeps the
inventory order, local highlight and reactor disclosure without confusing reaction and match-making Like.
Production `ReactionLongPress` opens that sheet directly and retains the message's existing
edit/delete/forward actions alongside its reactions. Deleted texts offer no picker. `MessageReactions`
uses the same sheet and exact `submitReaction` key for text, photo and sticker targets, with
pending/failure states, IO-bound native submission and a full-target stale-opening guard.

**Why.** The 15-minute grouping rule follows the approved Desktop contract. Flat rows avoid nesting an
arbitrarily long same-author group into one lazy item, preserving viewport composition and exact scroll targets.

Android presents metadata groups separately from 1:1 conversations. `ChatFeed` reads authoritative
`GroupView` rows; opening one creates a `GroupFeedModel` keyed by group and feed version, whose
snapshot renders current texts, system events and mentions in English and Russian. Only the current
successful snapshot clears that group's reaction unread flags through `GroupFeed`; failed or stale
snapshots leave them unchanged. Chats creates a group from a name, optional description and
whitespace-separated initial Peer IDs, or joins through
a pasted invite. An owner/admin can create an invite with an optional maximum-use count and required
approval, and approve pending requests for the open group; ordinary members do not see these controls.
The bounded member list follows the Desktop matrix: owners/admins can add and remove, while only the
owner can ban or toggle Admin/Member. Remove, ban and role changes require confirmation with the full
Peer ID; operations retain the exact group/target identity and reject duplicate or stale completion.
Shared native operations decode invites without logging secrets, fetch verified profiles and
KeyPackages, validate authorization and submit durable writes. Generic failures retain drafts; stale completions cannot repaint another opening or
group, and the existing pair-chat composer and presentation remain unchanged.

iOS lists the same authoritative `GroupView` rows separately from 1:1 conversations. Opening one
loads messages, system events and mentions through `GroupFeed` under the current identity lease and
`chatsLock`; loading and failure stay distinct. The read task is keyed by owner, 16-byte group ID and
feed version, and its result is installed only for the current context. Only that current successful
result clears the group's reaction unread flags through `GroupFeed`; failed or stale results retain
them. English/Russian and Dynamic
Type use the existing scrolling form and caption components; Back preserves the 1:1 route.
iOS creates and joins groups through native `ChatSession` operations. Owners/admins can create
invites with optional maximum uses and required approval, and approve pending requests; ordinary
members do not see those controls. Sheets retain drafts and use opening UUIDs to reject retired or
replaced completions. Join submission, invite creation, clipboard Copy, generic failures and pending
refresh are localized in English/Russian and respect Dynamic Type; invite secrets are never logged.
The lazy iOS member list follows the Desktop matrix: owners/admins add and remove, while only the
owner bans or toggles Admin/Member. Full-Peer-ID confirmations retain exact group/target identity
and reject duplicate or stale completions. Removed and banned states remain visible without actions.

The saved own profile for mutual eligibility is still read in IO through the common native parser;
an incomplete own profile refuses mutual search instead of silently omitting its conditions.
Run and Cancel actions capture their presentation revision. Admission, completion, cancellation
and owner retirement invalidate older callbacks. Only the admitted operation may install its
result and newly offered fields; cancelling presentation does not pretend native work completed.

Android implementation checkpoint: a loaded profile offers **Share profile…**.
The native destination dialog lists open chats except the profile owner, using
contact names where available. It explains an empty list, prevents repeat sends
while busy, keeps choices after a failed send, and distinguishes queued delivery
from success. After either stored outcome the user can open the destination chat.
Cancel before selection sends nothing. This native dialog is not represented in
the static prototype yet. Exact profile links in live messages render as buttons;
only a press loads the verified profile, whose Back returns to the original chat.

iOS shares both own and other profile cards through `submitProfileShare`; candidate destinations
exclude the profile being shared and non-open chats. The inline chooser retains choices on failure,
reports queued delivery separately, and offers navigation to the destination after commitment.
Own cards expose sharing without like, pass or block. Captured feed ownership and the current
page/chooser opening constrain asynchronous presentation; core admission remains authoritative.

Control IDs and states for every screen of the Android client. The static prototype in
The Android PIN setup and unlock composables declare `@PrototypeKey` with the reference
states `lock-setup` and `lock-unlock`. Biometric mode uses `lock-biometric-unlock` and
hands authentication off to the system prompt. The search, conversation list and conversation screens
use `search`, `chats` and `chat`. `make quality` checks that declared keys exist in the Android
prototype and requires keys for PIN setup, PIN unlock, search, chats, conversation, profile
and network. Network and profile forms share their containing screen’s key. Device, identity
removal, chat clear/forward/rename, linking, language, lock settings and publication surfaces
use their corresponding reference states. Device disconnect uses `devices-confirm`. Settings, update notices and link review use
`settings`, `update-notice-package`, `update-required` and `link-review-ready`. The cache confirmation uses
`media-cache-confirm`. The prototype chat opens its photo preview and send confirmation at `chat-photo-draft`. Profile sharing uses `profile-share-dialog` to choose a chat and
`profile-share-sent` to open it after sending. The chat sticker picker uses `sticker-picker-ready`. Saved packs use `stickers-ready` and `stickers-remove-dialog`. The Android prototype screenshot
suite includes these states and the biometric, cache, photo and profile-sharing states.
Removing a profile photo uses the `photo-remove-dialog` confirmation state.

The native Android composer emits Attach and Stickers only for an open conversation. Loading,
none, received/sent request and closed states show neither disabled media buttons. Hiding a
focused media control clears focus; first-message and received-request text policies are unchanged.
The key check discovers Android functions named with a `Screen`, `Form`, `Dialog` or `Sheet` suffix.
Review and remove obsolete inventory entries when deleting their Android functions.
The root navigation host delegates to the individual screens. Settings panes declare their own keys, including identities, blocked profiles, passed profiles
and received views.
Identity loading uses `identity-loading`. Identity selection uses `picker`, recovery uses
`recovery`, and failure to open storage at startup uses `startup-storage-error`. First-run identity
creation, network setup and the identity durability notice also declare prototype keys. Loading
network settings before first-run setup uses `startup-network-loading`.
The identity sheet uses `switcher`. The chat clear confirmation and saved sticker manager declare
keys on their dialog views as well as their entry points.
Identity removal uses `remove-loading` while the review is read and `remove-read-failed`
if the read fails. Both states declare prototype keys and offer cancellation.
Blocking a chat participant uses the `chat-block-dialog` confirmation state.
Device-link approval starts at `owner-code`. The confirmation for deleting a sent message or sticker uses the shared `delete-dialog` state.

`clients/android/prototype/` is the layout reference: Material 3 phone layout, light and dark,
every state below, no logic, not shipped. It reuses the desktop prototype wording
(`clients/desktop/prototype/strings.js`) and overrides only the Android lines in its own
`strings.js`. `make ui-prototype-android` saves every state in English and Russian, light and
dark, at 360 and 412 px and normal/200% text-only zoom to
`build/ux-research/prototype-android/<state>[-dark][--text200]-<lang>-<width>.png`
([UI testing](../testing/ui-testing.md#android-prototype-screenshots)).
[v0.0.1 client screens](v0.0.1-client-screens.md) holds the behaviour contracts;
[desktop screens](desktop-screens.md) the same IDs for the desktop shell.

The Android client follows this prototype, and its test tags are the IDs below. The sections below
note every difference from the prototype. `make quality` checks that every ID and state in backticks on
this page is an id or a data-on state in the prototype. The prototype wording is a draft; the shipped strings stay in
`clients/android/app/src/main/res`.

## Layout

Android Settings → About and iOS identity settings show received and sent payload bytes for the
active identity and the message-store size. Refresh rereads the measurements. Traffic is unavailable
until the current process records payload I/O for that identity.

The iOS Appearance picker stores one device-wide preference. Follow system is the default.
The selected SwiftUI color scheme applies at the window root, including the app-lock screen.
The iOS Media cache section uses the active identity's shared cache snapshot for retention, budget
and usage. Clear requires confirmation. After a storage error, refresh reloads the saved budget
and reenables edits only after a successful read.

In the static prototype, top/back bars and navigation grow with enlarged text instead of clipping
it. Navigation labels and unread badges remain complete; distinct controls, hints and identity-sheet
rows retain the spacing required by the [review criteria](review-criteria.md#layout-l1-l2).
Native iOS chat unread counts use an accent `CountBadge`: a scaled circle for one digit and a
centered capsule for multiple digits, with the full localized unread accessibility label. Zero
unread keeps the badge absent.
All static code values use one shared document-wide identifier formatter, preserving raw copied
text; hidden states take precedence over its presentation. Picker, search and chat lists separate
rows and status/actions, and message actions wrap with the existing spacing tokens.
Profile birth fields use the adaptive desktop grid pattern, keeping values readable as fields
move onto separate rows. The relationship-goal field reuses the shared wrapping choice dialog;
`profile-goal-dialog` shows it open. Its labelled opener displays the complete selected value,
and the hidden `profile-goal` select retains the value and choice semantics.
Android measures the year and month/day content using the current Compose typography and control
padding. It places the three fields in a row when they fit and stacks them when space is limited.

Phones get one screen at a time. Five top-level sections sit in a bottom navigation bar; each has
a top app bar with its title, the connection status and the identity avatar. Detail
screens (a found profile, a chat, the app lock settings) replace both bars with a back bar.
Dialogs are Material dialogs over a scrim; the identity switcher is a bottom sheet.
In the static prototype, scrims cover the viewport and scroll independently of the background.
Oversized dialogs and sheets start at a reachable edge so their text and final actions can be
scrolled into view at enlarged text sizes.

| Control | ID | Notes |
| --- | --- | --- |
| Search | `nav-search` | First bottom-bar item |
| Chats | `nav-chats` | Badge `chats-unread`: unread messages plus message requests, a request counting once; follows Search |
| Profile | `nav-profile` | Bottom bar; the start section, after Chats |
| Network | `nav-network` | |
| Settings | `nav-settings` | |
| Connection status | `connection-status` | Top bar chip; opens Network |
| Identity avatar | `identity-switcher` | Top bar; opens `switcher` |

## App lock

`lock-setup`: the first launch, before any identity. A PIN of 6 to 64 digits, or device
biometrics; the device screen lock recovers a forgotten PIN.

| Control | ID | Notes |
| --- | --- | --- |
| PIN, repeated | `pin-set`, `pin-repeat` | On the page above the actions; the prototype omits them |
| Set PIN | `lock-set` | Primary |
| Use device biometrics | `lock-biometric` | Only when enrolled |
| Skip | `lock-skip` | Text button |

`lock-unlock`: every fresh start while a PIN is set.

| Control | ID | Notes |
| --- | --- | --- |
| PIN | `pin-unlock` | Numeric |
| Wrong PIN | `lock-error` | Shown after a wrong PIN |
| Unlock | `lock-unlock` | Primary |
| Use device screen lock | `lock-device` | Always offered; the primary action once too many wrong PINs require it |

`lock-settings`: from the Settings row `lock-settings`, or the last action on `picker` and
`recovery`, the only path there while no identity opens (not in the prototype); back with
`lock-back` or the system back, to Settings when an identity is open.

| Control | ID | Notes |
| --- | --- | --- |
| Current PIN | `pin-current` | Needed for both actions |
| New PIN, repeated | `pin-set`, `pin-repeat` | |
| Change PIN | `lock-change` | Primary |
| Turn off PIN | `lock-turn-off` | Danger text button |

## First run

`wizard-identity`: step 1 of 2. Android keeps the key in Android Keystore, so there is no
storage choice; `key-store` says so and `no-backup` says there is no backup. Nothing is
created before `create-identity`.

`wizard-network`: step 2 of 2, may be skipped: `peer-id`, `copy-peer-id`, `network-name`,
`seeds`, `skip-network`, `check-connection`, as on the desktop. Beyond the prototype, Android
checks and activates in two steps: a connected check replaces the primary action with Continue,
which activates the network, and a second Continue leaves the wizard. It also keeps Save draft and
a draft status line for leaving the settings unchecked.

`picker`: several identities and none chosen, the list `identities` of `pick-1`, `pick-2` by
short Peer ID, and `add-identity`.
`recovery`: the chosen identity cannot be opened (`recovery-reason`, `recovery-details`,
`copy-recovery-details`, `recovery-peer`); `retry`, `switch-identity` and `remove-identity`.
Nothing is created in its place.

## Sections

The IDs inside each section are the desktop ones; only the frame differs.

- Profile, `profile` and `profile-hidden`: the form (`profile-hidden`, `profile-name`,
  `profile-gender`, `profile-goal`, `birth-year`, `birth-month`, `birth-day`, `profile-country`,
  `profile-place`, `profile-more`), `profile-save` and `profile-publish`. The optional public
  name is trimmed on save, and a refused one leaves the saved draft unchanged. `publish-dialog` and
  `publish-progress` show `profile-public-fields`, `profile-attested`, `profile-disclosure`,
  `profile-cancel` and `profile-publish-confirm`. On Android the `profile-hidden` switch
  turns on once a profile was published and needs an answering node; off opens the publish dialog
  and stays on until the publication succeeds, as on desktop. Its progress state shows the saved proof nonce
  instead of the elapsed time, and the signed readback appears on the form after the dialog closes.
  Prototype-only owner recovery uses `search-recovery-review`, `search-recovery-busy`,
  `search-recovery-pending`, `search-recovery-sent`, `search-recovery-stale`,
  `search-recovery-error`, `search-recovery-unsupported`, `search-recovery-review-required`,
  `search-recovery-link-pending`, `search-recovery-version-exhausted` and `search-recovery-wrong-owner`.
  The `search-recovery` card names
  `search-recovery-owner`, explains `search-recovery-status` and offers the explicit
  `search-recovery-action` or `search-recovery-cancel`. Opening/cancelling never signs; retries
  deliver only already-confirmed core records. Closing a committed result cannot cancel delivery.
  Native Android now prepares an original-owner FFI review beside the existing editor, preserving
  unsaved fields. Explicit confirmation alone queues withdrawal; retries deliver only that confirmed
  record. Retiring an opening releases its handle after admitted IO completes. Native pending state
  gives no unsupported-server diagnosis: only the core's queued/acknowledged result is shown.
  Typed review refusals require fresh preparation; only generic backend delivery failure offers
  another delivery attempt against the same confirmed record. A failed confirmation does not prove
  that nothing was queued, so dismissing that outcome is labelled Close rather than Cancel.
  Source-bound native runtime and geometry acceptance remain pending.
- Network, `network`, `network-checking` and `network-error`: `network-name-field`,
  `network-seeds`, `seed-rows`, `check-and-connect`, `cancel-check`, `network-error-details`.
  One action checks and, when a node answered, activates; a failed or cancelled check keeps the
  previous network. Android's status line names the active network, and its row texts say why a
  row failed in more detail than the prototype's.
- Search, `search`, `search-loading`, `search-empty` and `search-error`: `search-age-min`,
  `search-age-max`, `search-country`, `search-place`, `search-more`, `search-employer-any`,
  `search-employer-same`, `search-employer-exclude`, `search-company`, `search-employer-notice`,
  `run-search`,
  `search-results` with `result-1` and `result-2`, `search-again`, `search-cancel`,
  `search-failures`, `search-open-network`, `search-retry`. Android shows filters only for the
  fields the nodes offered, so a first sample comes before them; the employer filter runs on the
  device after verification, so it is always shown, with the notice that it cannot hide the user's
  own profile from colleagues; a result shows the short Peer ID,
  possible age and country, and opens the found profile; Cancel abandons the answer while the node
  call runs to its end; Open Network and Retry sit under the failure notice and hide for an age no birth
  date fits; the intro also says that profile fields are self-stated, which the prototype omits.
- Chats, `chats`: `chats-liked`, `chats-requests`, `chat-list` with `chat-1` and `chat-2`, and
  `chat-muted` on a muted peer's row. On
  Android both top rows always show, with a count from local data, and expand their lists in place.
  Liked you fetches the verified profiles when it opens and each opens the found profile, so a peer
  no node returns counts but has no row. Message requests stay out of the chat list and open the
  chat. A chat row and the chat header name the peer by the desktop rule
  ([contact names](desktop-screens.md)): the local name; else the public name, Verified or Not
  verified and the short Peer ID; else the short Peer ID; with the main photo once fetched. The
  row opens the chat. Android uses the core-selected bounded typed preview and its original time,
  including photo, sticker and shared-profile labels. It does not borrow older retained message text
  or time, truncate again, or fetch linked profiles/media while formatting. Preview text wraps above
  metadata so a timestamp cannot squeeze it out. iOS also shows the typed preview and original time,
  and places metadata below the preview at accessibility Dynamic Type sizes. Full messages stay in
  the conversation.
  `chat-rename` in the chat menu names the peer on this device. On iOS and macOS
  the menu also opens a sheet with the safety number and QR code, without a copy, a scan or a
  verified mark. The app receives
  the mailbox every minute while it is in the foreground, on every section and in a chat, and a
  background job about every 15 minutes otherwise ([privacy](../security/privacy.md#local-notices)); failures
  stay quiet.
- The Android profile prototype opens a separate contact-safety screen. Back returns to the
  profile state from which the screen opened. The screen shows the grouped number and sample QR
  code with loading and read-error states. It models the system
  image picker and distinguishes a matching image, an invalid image and another contact’s QR code.
  Showing or scanning the code leaves the verified mark unchanged. A separate confirmation starts
  verification and presents progress, failure and success. Removing the mark or showing a new-device
  notice clears it. Acknowledging the notice leaves the contact unverified. The copy states model
  sensitive clipboard feedback. The native Android profile opens the same separate screen and
  uses the selected identity's core state for displaying, comparing, and confirming the code.
  A verified mark or a pending device-change notice appears on the profile, in the chat and
  in the list. The system picker accepts PNG and JPEG images. Copy marks the clip as sensitive on Android 13
  and later, and attempts to clear that same clip after one minute when the app can access it.

  **Why.** A separate screen keeps the comparison and its result associated with the selected
  contact at large text sizes. A system image picker fits the approved scanning scope and keeps
  camera access out of this flow. Explicit confirmation preserves the same trust decision as
  Desktop after a manual or QR comparison.
- Profile receiving, Devices and owner approval have native implementations described below.
  The desktop defines the shared linking contract, see
  [desktop-screens.md](desktop-screens.md#linking-this-computer).
- Settings, `settings`: a fixed category hub, with no identity/peer rows or destructive actions.
  Native iOS uses the same six categories and back navigation. Account opens separate, searchable
  identity and device lists from count-bearing rows. Network and link setup stay under Account.
  Privacy opens separate blocked and passed collections with counts. Native iOS top-level links and
  detail headings use matching decorative profile/palette/shield/bell/photo/info symbols. Collection
  totals use a neutral `CountBadge`, and the parent accessibility label/value speaks label plus total.
  Nested collections retain their existing presentation. Manage stickers in the chat picker.
  Categories are `settings-appearance`, `settings-privacy`, `settings-notifications`,
  `settings-photos`, `settings-account` and `settings-about`. Each has a
  back bar; detail categories hide the shell bars. Native Android root links and category headings
  use matching decorative profile/palette/shield/bell/photo/info icons before their localized text;
  nested collections and the 48dp Back action are unchanged. Hash links demonstrate navigation only.
  Appearance retains `theme` (`theme-system`, `theme-light`, `theme-dark`) and the
  `language` select. Its shared wrapping picker is captured as `settings-language-dialog`:
  the system default precedes every registered catalogue, named by its own language name.
  Cancel/Escape preserve the locale code and restore focus; this static demonstration does
  not change the page locale or persist the choice.
- Privacy contains immediate switches `send-views`, `send-read-receipts`, `send-typing`
  and the `presence-audience` radios. Native iOS displays both audience options as separate rows
  and marks the saved selection visually and for VoiceOver. Its hint scopes these preferences to
  this identity on this device. Native Android persists views/read-receipts/typing through independent common-core
  preferences, with disabled unknown/busy switches, confirmed readback and read-only retry.
  The presence audience also uses common-core foreground send policy. Its native activity visual
  suite covers active/unknown list and chat marks plus matches/nobody/loading/failed audience reads;
  controlled samples cannot announce activity and still require source-bound capture/frame review.
  Explicit shown profile pages
  submit optional views through the common owner/network-bound opening; source-bound runtime
  acceptance remains separate. Typing delivery stays planned for a
  [future direct client path](read-receipts.md#typing-indicators).
  Separate count links open `settings-blocked` and `settings-passed`.
  Native Android also links to `settings-views` through `open-settings-views`. This read-only
  received-view collection returns to Privacy and retains full Peer IDs and core-formatted UTC
  dates. It has loading, empty, known rows, initial-read failure and retained-row refresh failure
  states (`received-views-loading`, `received-views-empty`, `received-views-error`). The shared
  `collection-*` controls search/page locally; `received-view-date-N` and `received-view-open-N`
  belong to the current page's unchanged targets. Only explicit Open profile fetches a profile.
  The prototype includes list/loading/empty/error/retained-error variants in the capture inventory;
  functional demonstration and rendered/native geometry acceptance remain separate from implementation.
  The distinct `lock-settings` row opens app lock, whose scope is the whole app.
  Notifications has `message-notifications` and `notice-content` (`notice-fixed`,
  `notice-name`, `notice-text`). Photos uses `photo-mode`, the `keep-photos` switch,
  numeric MiB `photo-cache-size`, a usage hint and `photo-cache-clear`.
  Native Android now implements the download-mode radio group through the common core API;
  retention, exact numeric MiB budget, byte usage, refresh and confirmed cache clear use shared core
  input and current-state edit policy. Native runtime and visual acceptance remain separate.
- Account also opens the own-device prototype through `settings-devices-open`.
  Its states cover `devices-loading`, `devices-saved`, `devices-ready`,
  `devices-verified-saved`, `devices-offline`, `devices-no-profile`, `devices-empty`
  and `devices-error`. Saved rows remain distinct from a verified reply; an absent network
  profile or empty list never acknowledges revocation. Empty saved rows after an older/equal verified
  reply retain the saved-fallback label; only empty rows projected from the remote source describe
  an empty verified directory. `devices-confirm`, `devices-revoking`,
  `devices-uncertain` and `devices-gone` show explicit confirmation, admitted work,
  unconfirmed partial completion and acknowledged completion. The current device is first and
  cannot be disconnected here. Retry retains the displayed original target; copied-key and
  local-copy warnings remain. Search and paging use the existing prototype collection component.
  Native Account → Devices routing and widgets now use the retained IO presentation worker and
  common device snapshot. Local collection search/count/page bounds remain in Rust. The confirmation
  names the immutable original key before its consequences; admitted work disables Cancel/Back.
  Acknowledged revoke and subsequent cache-read failure remain separate visible results. Generated
  bindings, real JNI and full native EN/RU visual acceptance still require CI.
  The owner approval prototype opens through `owner-open`: `owner-code`, `owner-malformed`,
  `owner-expired`, `owner-preparing` and `owner-prepare-error` show input and read-only preparation.
  `owner-confirm` displays the original owner and public recipient code before the full-control
  and physical-possession warnings. `owner-confirm-expired` refuses sending; `owner-sending`
  disables dismissal and repeat submission. `owner-send-error` retains the target and explicit Retry;
  `owner-send-expired` preserves both expiry and potentially partial encrypted delivery.
  `owner-send-check-error` retains that uncertainty alongside an unavailable code check and disabled Retry.
  `owner-sent` acknowledges sending, never recipient installation. Closing cannot recall delivered
  data. Native Devices now opens the same flow through its retained IO worker, with scrollable
  confirmation, public owner/code copy actions and WindowInfo-driven Cancel focus. Preparation can
  dismiss; admitted send rejects Back/Cancel and repeats. A retired dialog cannot act on a successor.
  An unavailable code check preserves earlier send facts and asks for result review rather than
  claiming nothing was sent. Native EN/RU visual and actual UI/JNI transfer acceptance remain open;
  static outcomes perform no validation or writes.
- Account links to `settings-identities-screen`. Its `settings-identities` list preserves
  `settings-remove`, `settings-remove-2` and `settings-create`. Blocked and passed have
  `blocked-list` and `passed-list` in the `blocked` and `passed` cards:
  `retry-revocation-1`, `unblock-1`, `unpass-1`, `blocked-none` and `passed-none`
  retain their meanings. All three collections reuse the desktop prototype controller:
  search, Previous/Next/Refresh, live status, at most 32 mounted rows and entry counts.
  Search matches the complete local fixture text and resets paging; Refresh restores fixtures.
  A stale completion after navigation cannot replace a different view. Rows wrap their complete
  raw identifiers and action labels; native rows share the receiving/device eight-character display
  groups while accessibility and action targets retain raw values. Peer ID/local-entry labels and
  spacing separate identifiers from status and actions; the shared formatter leaves copied text unchanged.
- Android remains a light client, with no embedded store/search node controls
  ([embedded node](desktop-runtime-lifecycle.md#why-the-desktop-node-runs-in-the-app)).
  About retains the version and disabled `updates` placeholder: `update-6h`,
  `update-12h`, `update-24h`, `update-7d`, `update-state` and `update-check`.
  It sends no request and saves nothing. Five `update-notice-*` samples (package, source, saving,
  write-error and open-error) render the native notice copy with installed/available versions.
  `update-notice-open` is the single default action and records the fixed sample release-page
  handoff; it never installs or dismisses.
  `update-notice-later` and Escape await an explicitly released acknowledgement; failure retains the
  notice, success closes it while `update-available-badge` remains on Settings. Pending and retired
  callbacks are refused. These are controlled presentation samples, without real feed/storage/browser IO.
  Native update Settings additionally exposes app/channel notification permission only for a supported
  available offer. Its explicit foreground action is independent of message preferences; pending and
  retired openings reject repeated launches and stale results. Checking the feed remains disabled.
- `remove-dialog` and `remove-offline` use the identities screen as their background.
  `remove-title`, `remove-peer`, `remove-confirm`, `remove-cancel`, `remove-action`,
  `remove-cancel-offline`, `remove-retry` and `remove-anyway` retain the removal contract.
  A published profile is withdrawn before the key goes; if withdrawal cannot be confirmed, offer
  Retry, Remove anyway and Cancel. The native warning promises no fixed remote-expiry deadline:
  nodes retain the profile until expiry and another device may renew publication. It does not
  assert that no node accepted a request merely because native completion failed. A key that
  cannot open cannot sign the withdrawal and skips it.

The native chat form belongs to the actual opened identity object and peer. Changing the peer
or reopening the same slot/Peer ID creates fresh draft, edit, confirmation and pending presentation
state; it cannot inherit a different conversation's Clear confirmation. Native operations already
admitted retain their existing lease lifetime. Saved edit/delete selectors include the complete native
author, group and message ID; different authors cannot alias when group/ID coincide. Old incomplete
saved selectors refuse lookup and an unresolved edit cannot become a new send. This is transient UI
selection formatting; stored messages, wire bytes and native authorization remain unchanged.

Native Android Clear reads its owner/peer target through the common native admission check before
it enables confirmation. The scrollable warning shows the contact label and complete copyable Peer ID
before consequences: local messages and kept originals go, the other person keeps their copy,
unsent messages and pending sticker-pack requests are cancelled, saved packs and the match remain,
and cleared messages do not return on redelivery. A failed target read offers verification retry;
unknown targets cannot authorize Clear. Closing the dialog retires its callbacks. The mutation
rechecks admission under its native lease; a previously displayed target is not authority.

Shared native confirmation controls retire their installed callbacks when dismissed, confirmed or
removed from composition. Chat Block additionally requires the current Block dialog and an idle form;
message Delete requires the exact current selected message and an idle form. Changing that selection
creates a new confirmation opening. Both controls disable while admission is unavailable; an old
callback cannot cancel a replacement dialog or reuse its action. Native actions retain all existing
validation and leases, and Delete captures the selected message before clearing its presentation.

Native Android text forwarding offers Forward on own and received live text, matching desktop;
deleted texts, photos and stickers do not gain this action. The native layer projects validated
other open destinations. The scrollable dialog uses the core-backed collection search/pages and
keeps the chosen label and complete Peer ID visible independently of the current page. Forward
requires explicit confirmation; Cancel before submission stages nothing and can dismiss a target
read without interrupting native work. A replacement opening owns its own loading state; an old read
cannot publish its result/error or clear the new busy state. Actual send work disables duplicate
submission and cancellation; errors offer read refresh or explicit send retry. Accepted and queued results are
terminal for that opening and navigate to the destination, whose persisted delivery state remains
the authority for pending/node-accepted feedback. Draft/edit state is not consumed by forwarding.
The scope belongs to the actual identity opening and source chat; retired callbacks/completions
cannot navigate in a replacement. The static prototype includes ready/loading/empty/read-error,
send-error/pending/sent/queued and received-message-menu states. Its 40 illustrative destinations
use the shared 32-row pager and full-ID search; they authorize no native operation. The sent/queued
fixtures replace the source history with the destination's forwarded text and do not imply Read.
Rendered prototype review and actual JNI/UI runtime acceptance remain required before release.

Android Account settings includes Receive a profile for a configured phone. Creation is explicit;
the screen displays the original core QR, code and localized expiry, polls the same retained receiver,
and uses non-blocking native phases during writes. Cancellation cannot claim rollback after admission.
Original typed failure boundaries and reserved destination remain available until explicit disposition;
returning to the app rereads current selection rather than selecting a stale receipt. Finish device setup
uses the original destination and retained native adoption review for enrollment/private synchronization,
without publishing edits. Typed recovery/authorization refusals require their own review or owner approval;
only backend failures offer ordinary explicit retry. First run also offers Receive my existing profile:
only an explicit choice creates its wizard identity, then the shared network form checks and activates
before the QR step. Cancel preserves that identity and saved network draft. Navigation restoration
stores only the source identifiers and requires another explicit code creation; core checks whether
the wizard may be cleaned after success. Private-state recovery screens, owner approval and
device-list screens remain planned; native runtime and screen review are still required. Code lifetime,
installation receipts and authorization stay in shared Rust. The static Android prototype now includes
explicit receiving, typed failure and separate setup states, plus first-run network activation without
Skip. Its QR is a layout stand-in; the APK uses the core matrix. The static field comparison covers
all 31 core field groups, explicit source choices, full values and photo-reference disclosure, read-only
preview, saving, saved and recovery states. It starts without selected answers and preserves choices
when returning from preview. Its sample values and photos prove no native authorization or write.
The native comparison uses the same explicit full-value form, including unknown unsigned codes,
partial dates, complete coupled groups and bounded photo thumbnails from the original slot. Photo
references remain inspectable when pixels are unavailable; retry never selects a source. Returning
from the core preview preserves choices; reopening the form or replacing its native opening clears
them. Saving and photo reads outlive UI cancellation through the retained worker. Confirmation uses
an explicit completion result rather than relying on an observed busy frame. Native runtime and
complete screen review remain required before release.

Android screens may be reviewed and implemented individually against the frozen criteria and the
corresponding desktop behavior. The complete prototype review and per-client impact review remain
v0.0.1 release requirements; this delivery order does not waive criteria or native verification.

Native Android profile pages include a private Save/Remove action and a private note editor,
scoped to the current identity and profile opening. Both use common-core local operations even if
the public profile cannot be loaded. Search's saved-profile collection reads local IDs/cached labels;
only an explicit row Open enters the ordinary verified profile-loading route. Note load failures
stay distinct from empty text, failed saves retain the draft, and stale presentation completions
cannot update another opening. Notes never enter public profile fields, likes or chat content.

Native Android identity/blocked/passed collections use the common-core 32-row search/paging
projection. Search checks complete local IDs without fetching profiles; refresh rereads native state
and failed reads preserve known rows. Input, navigation and coroutine ownership retire with the
collection opening. Rows show complete identifiers with wrapping; actions occupy their own line
below the identifier so enlarged labels cannot consume its width. Identity removal retains the
inventoried raw slot target and existing confirmation/active-selection behavior. Native
runtime/visual acceptance remains separate.

iOS identity, device, blocked/passed and saved-profile collections use the same common-core
32-row search/paging projection. Search covers complete local IDs and cached local names; every
opening owns its query and cursor, refresh rereads native state, and failed reads preserve known
rows. Paging never replaces an action target with its shortened display label.

Native Android Settings uses the six-category hub. Detailed panes hide the shell bars and provide
UI/system Back: identity collection returns to Account, blocked/passed return to Privacy, and
categories return to the hub. Appearance, receipts, notices, photo download modes, identities,
app lock, blocked/passed, disabled updates and version retain their existing native controls.
Only the presentation route survives the app-lock settings overlay; changing identity creates
a fresh route object, so callbacks from an old owner cannot navigate the next one.
The receipt switch defaults off;
notice delivery defaults on with fixed “New message” content. Turning delivery on requests
notification permission on Android 13+; when blocked, Allow asks again or opens system settings.
Content selection is disabled while off and retains its choice. Failed reads/writes preserve the
last shown values/list and explain the failure. Token-revocation retry reports its outcome.
The remaining catalogue-driven menu, collection pagination/search and missing privacy/activity
controls remain planned. Source implementation and prototype captures do not
establish native runtime or visual acceptance; Settings still requires its owner visual review.

The theme and language follow the system by default; the prototype shows the dark theme with
`?theme=dark` instead of a separate state. On Android a picked theme applies at once. A picked
language relaunches the activity back into Settings; with an app lock on, that asks to unlock
first and returns to the first section, as any activity relaunch does.
On iOS the root window applies the stored appearance choice. The EN/RU launch journeys exercise
both explicit appearance choices across relaunch and return the preference to System.

## Detail screens

- Found profile, `profile-view`, `profile-view-match` and `unlike-dialog`: `view-back`,
  `view-photos`, `view-peer`, `view-like`, `view-unlike`, `view-message`, `view-match`,
  `view-fields`, `view-pass`, `view-unpass`, `view-block`; `unlike-confirm` and `unlike-cancel` in
  the dialog. Android has no `view-photos` yet. Opened from a chat, or
  after the app was recreated, the page fetches the profile from the network and offers a retry; it
  hides `view-like`, `view-message`, `view-pass` and `view-block` on the own profile. A failed like that stayed
  staged says it goes out when a node answers; any other shows why, and the stored likes decide the
  button. `view-pass` sits below the profile and is not offered while a like stands; a pass hides
  `view-like` until `view-unpass` undoes it, and the peer is not told. `view-block` sits beside it,
  asks first in the dialog the chat menu uses, then leaves for Chats, whose note says the outcome.
- Chat, `chat`, `chat-closed`, `chat-first`, `chat-request`, `chat-menu`, `chat-clear-dialog`,
  `chat-cleared` and `delete-dialog`: `chat-back`, `chat-profile`, `chat-more` with
  `chat-clear`, `chat-mute` and `chat-block`, `chat-thread`, `msg-menu` (long press on an own
  message),
  `chat-input`, `chat-send`, `request-block`; `chat-clear-confirm` and `delete-confirm` in the
  dialogs. Android has `chat`, `chat-closed`, `chat-first` and `chat-request` with `chat-back`,
  `chat-profile`, `chat-first-notice`, `chat-closed-notice`, `chat-request-notice`, `chat-thread`,
  `chat-input` and `chat-send`, plus `chat-more` with `chat-rename`, `chat-clear`, `chat-mute` and
  `chat-block`, `chat-clear-dialog` and the `chat-cleared-note` above the thread after a clear.
  The static Android prototype uses the shared desktop catalogue: `clear.text` explains local
  removal and the peer's copy; `clear.pending` explains cancellation and saved packs, before
  the unchanged `clear.later` warning. Android overrides `clear.text` and `chat.cleared` to say
  this device rather than this computer, matching its native wording. Dialog titles wrap long words
  at enlarged text sizes;
  the chat header lets the contact shrink so its navigation controls stay inside the viewport.
  Clear names the contact in `chat-clear-name`, then shows the full `chat-clear-peer` under
  `chat-clear-peer-label`, before the consequences. The name and ID come from the same header
  fixture; the shared identifier renderer chunks the ID without changing copied text. Centered
  dialogs fall back to start alignment when taller than their available space, keeping the title
  reachable with enlarged text.
  `chat-rename` opens `chat-rename-dialog`: `chat-rename-input` starts from the local name, an
  empty one removes it, `chat-rename-save` saves and every row and the header read it again,
  `chat-rename-cancel` closes, and a line in the dialog says why a name was refused. A request hides
  `chat-block` and offers `request-block` on its notice instead. Unlike the desktop, a block asks
  first in a confirmation dialog, because the chat closes and Unblock sits in Settings; after a
  block the chat closes and a note on Chats says the outcome. When revocation is pending, the note
  directs the user to reconnect and retry in Settings. Opening a chat
  marks its texts read and, with `send-read-receipts` on in an accepted chat, sends the read receipts it owes while it stays on screen. A long press on an own message that is not
  deleted opens `msg-menu` with Edit, while the chat takes text, and `msg-delete`. Edit loads the
  text into `chat-input` under a line that says an edit is open, with a cancel that gives back
  the text typed before it; Send saves the edit and stays off for an unchanged text. Delete asks
  in `delete-dialog` with `delete-confirm`. A change stored on the device whose delivery failed
  says it is pending, and a failure says why. `chat-mute` reads Mute or Unmute notifications and
  hides while the peer has no chat; on Android it keeps the peer out of the new-mail notice,
  and the owner's other devices get the flag too. It opens from a Chats row and from `view-message` on
  the found profile, back always lands on Chats,
  and `chat-profile` opens the found profile. The first-message notice also shows before that
  message, and an own message reads Pending until a node takes it, Sent, then Delivered, and Read once the peer's read receipt covers it.

## Identity switcher

`switcher`: a bottom sheet `identity-menu` over the current section with the active identity,
`switch-to-2` and `add-identity-menu`. There is no sidebar, so the desktop menu state has
no Android counterpart.
