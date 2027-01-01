# Desktop screens

Desktop sections and dialogs with a reference state declare a prototype key in the production HTML.
Each key names a state in `clients/desktop/prototype/index.html`. `make quality` rejects a
production key whose reference state no longer exists and missing keys on sections, forms, dialogs
and standalone pages. Startup uses `boot` while loading and `boot-storage-error` if storage initialization fails. When removing a mapped desktop surface, remove its
obsolete entry from the test inventory. The profile detail, chat detail and settings panes with a reference
state also declare their prototype keys. The check requires a key on every settings pane. The prototype settings hub links to received profile views at `settings-views`. The screenshot suite includes received views,
message editing, photo retention and device link review. The generated profile choice dialogs
share the layout exercised by `profile-goal-dialog`. The photo retention confirmation uses `photo-keep-dialog`. Device link review uses `link-review-dialog`.

Control IDs and states for the [desktop shell](v0.0.1-client-screens.md#desktop-navigation).
The implementation and its UI tests use
these IDs; IDs already in the current client keep their meaning. The static prototype in
`clients/desktop/prototype/` is the layout reference: it shows every state with the shipped
stylesheet `clients/desktop/ui/style.css` and is not shipped itself. It models
keyboard navigation and dialog opening/dismissal, without backend actions. `make ui-prototype` saves every state in English and
Russian at 440 and 1280 px to `build/ux-research/prototype/<state>-<lang>-<width>.png`
([UI testing](../testing/ui-testing.md#desktop-prototype-screenshots)). The client already has the
shell with the Profile, Search, Chats and Settings areas, Profile's Network card and both first-run steps.
Chats now shows local requests, conversations and text history with send, Edit, Delete and Clear
controls; remaining chat actions and the switcher are planned. Its controller is
`clients/desktop/ui/chats-ui.js`, which imports Search's profile cards and the shared place
lookup. The page loads one ES-module entry (`entry.js`) and controllers declare their dependencies
with imports. `chats-share.js` owns the Forward/Share actions, `chats-photo-send.js` sends a picked
photo, and `profile-photos.js` shares its canvas encoding for the profile editor.
[v0.0.1 client screens](v0.0.1-client-screens.md) holds the behaviour
contracts.

`make quality` checks that every ID and state in backticks on this page is an id or a
data-on state in the prototype, so the page and the prototype cannot drift apart unnoticed.
The prototype wording is a draft; the shipped strings stay in `clients/desktop/ui/i18n`.

Identity Peer IDs use 64 lowercase hexadecimal characters, not the node's libp2p ID.
Their shortened suffix and fallback avatar letters retain lowercase spelling.
Both desktop views share the identifier formatter: code values have a separated monospace
container and breaks after eight grapheme clusters. Break nodes leave textContent and copy
ranges unchanged. Dynamic replacements use the same formatter. Engines without grapheme
segmentation preserve Unicode intact rather than split combining characters or emoji.

Local sticker import and collection-list commands back the Linux/Windows composer manager. Calls include the viewed identity's Peer ID to reject delayed
requests after a switch. TAR/WebP validation and file reads run in the blocking pool while an
identity lease keeps the slot open. Lists return 32-entry pages with sizes and individual errors.

## Sticker collection

The shipped composer opens the `sticker-picker` dialog with recents, saved-pack choices,
eight labelled image buttons per page, Previous/Next and Cancel. Manage packs opens
`sticker-manager`, containing `sticker-collection` and native disclosure `sticker-packs`;
Cancel/Escape returns to the picker. Closing the picker restores composer focus.
The collection no longer sits in Settings.
`sticker-import` opens a TAR picker; cancelling it changes nothing. The browser must
refuse files above 8 MiB before reading them. `sticker-refresh` restarts listing from
the first page; `sticker-next` opens the next 32-entry page. Loading and import
disable repeated actions while leaving navigation available. An admitted import may
finish after navigation, but its completion must not update a different view.

Prototype states: `stickers-empty`, `stickers-ready`, `stickers-loading`,
`stickers-error`, `stickers-importing` and `stickers-quota`.
`sticker-status` describes local progress and used space; `sticker-error` offers
Refresh after a read failure. `sticker-list` shows names, counts and encrypted sizes,
and retains unreadable entries. Each row labels its eight-hex-digit prefix as Pack ID using the
shared identifier presentation, without a peer-style `@` prefix. Remove names both the pack and
that prefix; its confirmation retains the complete identifier.
`sticker-unknown` explains space occupied by unrecognized or interrupted files.
Quota failure preserves the collection and asks for a smaller pack. Importing does
not publish or send anything. The shipped controller now connects these controls to local
commands. A durable picker send closes the picker while preserving the text draft;
delivery status stays in the thread. Pack choices are ordinary buttons with an announced
selected state, and long names wrap without clipping their distinguishing suffix.
[Sticker flows](stickers.md#flows) retain the typed request/retry/stop and media-fallback contract.

### Confirmed pack removal

Per-row actions `sticker-remove-1` and `sticker-remove-2` open
`sticker-remove-dialog`; confirmation does not depend on readable pack content.
`sticker-remove-name` and `sticker-remove-id` identify the exact pack. Its full ID
wraps at the midpoint without changing the value. `sticker-remove-hint` explains
local-copy removal and possible re-import, not erasure of copies elsewhere.

States `stickers-remove-dialog` and `stickers-remove-unreadable` show the normal
and unreadable-pack confirmations. `sticker-remove-cancel` has initial focus and
sends nothing; `sticker-remove-confirm` explicitly admits removal. The shipped
implementation closes the dialog on navigation, identity change or view replacement,
retains the exact originating view and copied PackID, and prevents duplicate writes.
After confirmation the dialog closes: `stickers-removing` disables repeated actions,
`stickers-removed` refreshes the remaining list, and `stickers-remove-error` states
that the outcome is unknown and offers Refresh. It must never promise preservation
after an unlink/sync error. The native command requires the viewed identity and retains
its lease through blocking removal, without loading or generating a sealing key.

## First run

`wizard-identity`: step 1 of 2. The system keyring is preselected when available; the file option
says the key is kept unencrypted. Nothing is created before **Create identity**.

| Control | ID | Notes |
| --- | --- | --- |
| System keyring | `system-choice` | Radio, preselected when available |
| File in the app folder | `file-choice` | Radio; says the key is unencrypted |
| No-backup line | `no-backup` | Calm text, no reminder later |
| Link to an identity I already use | `link-identity` | Creates an ordinary identity, then asks for the network and shows the link code |
| Create identity | `create-identity` | Primary |

`wizard-network`: step 2 of 2, may be skipped. Same form and outcome as the Network screen.

| Control | ID | Notes |
| --- | --- | --- |
| Peer ID | `peer-id` | Full ID |
| Copy | `copy-peer-id` | |
| Network name | `network-name` | Placeholder "Public network" |
| Bootstrap addresses | `seeds` | One host:port per line |
| Skip for now | `skip-network` | Left |
| Check and connect | `check-connection` | Primary, right |

## Picker and recovery

`picker`: several identities and none active, or after a removal. Every identity list (picker,
switcher, Settings) leads each row with a round avatar. Every ready identity can show the first
thumbnail of its profile draft from a sealed per-slot cache populated while that identity is active.
Missing or invalid cache entries retain the two fallback characters after "@" in the short Peer ID.
Inactive stores stay closed and no avatar read contacts a node. A short Peer ID is "@" and the
last 6 characters, longer until unique among the identity's known peers; the
full ID shows in the wizard, recovery and removal. Opened from an open identity, the picker and
the key-storage choice also show Cancel, which returns to that identity. Names and storage status
stay continuous; only an actual ID uses the dedicated identifier treatment.

| Control | ID | Notes |
| --- | --- | --- |
| Identity rows | `pick-1`, `pick-2` | Avatar, short Peer ID, storage kind |
| Add identity | `add-identity` | |

`recovery`: the active identity cannot be opened; the localized reason, then Details with the
state code.

| Control | ID | Notes |
| --- | --- | --- |
| Reason | `recovery-reason` | Localized sentence |
| Details | `recovery-details` | Collapsed; code and row |
| Copy details | `copy-recovery-details` | |
| Peer ID | `recovery-peer` | Full ID |
| Remove | `remove-identity` | "Remove this identity…", a quiet link under the Peer ID; opens the removal dialog |
| Use another identity | `switch-identity` | |
| Retry | `retry` | Primary |

## Shell

Every later screen sits in the shell. `switcher` opens the identity menu; `menu` is the
off-canvas sidebar at 640 px and below, opened by `menu-open` in the top bar.
In the narrow prototype's `switcher` state, the sidebar and scrim also open so the identity
menu remains visible; the covered content and top bar are inert. Narrow navigation scrolls
vertically when needed and keeps each item at its intrinsic height instead of shrinking its text.
With enlarged text, navigation labels wrap and unread badges grow vertically. The top bar
keeps the status dot and its text together and wraps that group when needed.

| Control | ID | Notes |
| --- | --- | --- |
| Open menu | `menu-open` | Top bar, 640 px and below |
| Active identity | `identity-switcher` | Avatar, short Peer ID, storage kind |
| Identity menu | `identity-menu` | Other identities and Add identity |
| Other identity | `switch-to-2` | |
| Add identity | `add-identity-menu` | |
| Search | `nav-search` | First navigation item |
| Chats | `nav-chats` | `chats-unread`: unread messages plus message requests; follows Search |
| Profile | `nav-profile` | `aria-current="page"` when selected; follows Chats |
| Settings | `nav-settings` | Last navigation item |
| Connection status | `connection-status` | Opens Profile → Network in the shipped app |

The shipped sidebar header shows the avatar and vertically centered saved profile name. The
avatar is the connection control, with a 10 px status dot stacked above other avatar content and
separated by a 2 px surface halo. Its centre is 3 px above and left of the avatar's upper-left
corner; only the localized connection state appears through its tooltip and accessible name, and the
control never exposes the network
name on this surface. Connected means one compatible node answered. The top bar repeats the status
as a word at 640 px
and below. `search-error` shows the offline shell; a failed check in `network-error` keeps the
previous network and its status.

## Profile

`profile`: the draft with **Hide from search**, whose hint says a known Peer ID still opens the
profile and fetched copies remain. `profile-hidden`: the switch is on, a tombstone is
published and a notice explains how to return. `profile-dark`: the same screen in the dark theme.

The native editor records the reviewed draft before proof and shows **Cancel pending publication**
for a saved job before dispatch. Reopening an identity resumes its saved job in the background.
Cancelling proof also retires the confirmed job. Desktop runs publication and mailbox catch-up
on its blocking worker and puts their larger async futures on the heap.
If cancellation is refused, the editor refreshes availability and preserves unsaved fields.

| Control | ID | Notes |
| --- | --- | --- |
| Status | `profile-status` | Not published before the first publish; draft changes, published version, or hidden |
| Hide from search | `profile-hidden` | Switch |
| Hidden notice | `profile-hidden-notice` | Only while hidden |
| Legacy Hide recovery | `profile-search-recovery` | Read-only preparation; explicit confirmation and retry of the original receipt |
| Photos | `profile-photos` | Up to six tiles, the first marked main; Move left and Move right stay below each image, with a circular 28 × 28 px Remove centred on the thumbnail's upper-right corner and no move past an end. A contrasting danger fill, surface cross and 2 px surface halo keep the badge visible |
| Add photo | `profile-photo-add` | Disabled at six; `profile-photo-limit` then replaces `profile-photo-hint` |
| Public name | `profile-name` | Optional, at most 64 characters, no hidden symbols |
| About | `profile-about` | Optional multiline draft text |
| Interests | `profile-interest-items`, `profile-interests`, `profile-interest-add` | Wrapping dismissible tags; Add interest stays 8 px below the input and 4 px above its hint |
| Gender | `profile-gender` | |
| Looking for | `profile-goal-choice` | Wrapping value button; `profile-goal` retains the core-generated numeric form value |
| Birth year, month, day | `birth-year`, `birth-month`, `birth-day` | Month and day optional |
| Shown age | `profile-age` | "31 or 32" for a partial date |
| Country, town | `profile-country`, `profile-place` | |
| More about you | `profile-more` | Collapsed optional fields |
| Save draft | `profile-save` | |
| Preview and publish | `profile-publish` | Primary; opens the dialog |
| Peer ID | `peer-id` | Full ID; follows the editor and primary actions |
| File-key backup | `file-backup` | File storage only; follows the Peer ID card |

Profile interests and Search excluded companies share one dismissible-tag presentation: a wrapping
label and a named trailing cross inside each list item. Groups use 8 px row/column gaps; close targets
are at least 24 × 24 CSS px and retain an unclipped keyboard outline. Removal preserves the owning
editor's next/previous/input focus rule. Add/Import company actions use the same 8 px separation.

Why: the maintainer approved this component and wrapping long labels on 2026-12-28. It avoids
variable-position full Remove buttons and repeated visual noise. Full-text rows were rejected as
heavier; truncation was rejected because it needs another full-label disclosure mechanism.

The inline recovery card appears only for a recoverable legacy Hide or a preparation failure.
It shows the original full Peer ID, a separate Copy action and explicit confirmation before signing.
Pending delivery retains that confirmed receipt for Retry; typed refusals require reading current
state again. Closing, leaving Profile, changing identity or hiding the document retires the opening.
Completion updates status metadata without refilling unsaved draft inputs. Prototype states use the
following names: `profile-recovery-review`, `profile-recovery-busy`, `profile-recovery-pending`,
`profile-recovery-sent`, `profile-recovery-read-error`, `profile-recovery-confirm-error`,
`profile-recovery-retry-error`, `profile-recovery-stale`, `profile-recovery-review-required`,
`profile-recovery-link-pending`, `profile-recovery-version-exhausted` and `profile-recovery-wrong-owner`.

`profile-goal-dialog` captures the open native choice dialog, `profile-goal-picker`.
It lists the core's six relationship goals plus unset, shows the current choice and has Cancel
without a default action. Values and labels wrap; Cancel and Escape preserve the form value.
The shipped choice button resolves `action.cancel` from every native catalogue; the native
profile smoke checks its generated label against the current localized profile Cancel wording.
Selection emits the existing numeric change event. A detached or replaced identity owner cannot
apply a stale choice or reclaim focus. Language selection remains an expandable catalogue.

`photo-remove-dialog` asks before a photo leaves the draft: `photo-remove-cancel` is left and
focused, `photo-remove-confirm` is right. A change keeps focus on the moved photo, or moves it to
Add photo after an add or a removal. Status line states are in
[profile photos](profile-photos.md#states).

`publish-dialog` lists the public fields, including any company already stored in the profile and
the number of photos, and needs both boxes;
`publish-progress` shows the proof of work with elapsed time. Cancel is left and focused.

| Control | ID | Notes |
| --- | --- | --- |
| Public fields | `profile-public-fields` | Exactly what is published, including the photo count; prototype fixture count matches its editor tiles |
| I am 18 or older | `profile-attested` | Required |
| Public fields may be copied | `profile-disclosure` | Required |
| Cancel | `profile-cancel` | Left, focused |
| Publish | `profile-publish-confirm` | Right |

## Network

`network`, `network-checking` and `network-error`. The existing Network card is last in Profile,
below the editor, primary actions, technical Peer ID and applicable file-key backup. Settings has
no Network category. The network name stands above the addresses, its placeholder says "Public
network" when empty. One **Check and connect**; a failure or cancel keeps the prior network.

| Control | ID | Notes |
| --- | --- | --- |
| Status | `network-status` | |
| Error details | `network-error-details` | Collapsed; code and row outcomes; the error says nothing changed |
| Copy details | `copy-network-details` | |
| Network name | `network-name-field` | |
| Bootstrap addresses | `network-seeds` | |
| Row outcomes | `seed-rows` | Answered, Checking or No answer per row |
| Cancel | `cancel-check` | While checking |
| Check and connect | `check-and-connect` | Primary |

## Search

`search`, `search-loading`, `search-empty` and `search-error`. Results are a random sample of
verified eligible profiles, not a complete list. The Desktop adapter adds the active Peer ID to the
existing blocked/passed exclusion list before fetched or cached results are projected.

| Control | ID | Notes |
| --- | --- | --- |
| Age from, to | `search-age-min`, `search-age-max` | |
| Country, town | `search-country`, `search-place` | Localized country picker with an unrestricted option; query values stay ISO codes |
| More filters | `search-more` | Collapsed |
| Search | `run-search` | Primary |
| Cancel | `search-cancel` | While searching |
| Status | `search-status` | "2 profiles" |
| Results | `search-results` | Cards `result-1`, `result-2` |
| Show another sample | `search-again` | Not in the empty state; the advice points at the filters |
| Failures | `search-failures` | Collapsed details show discovery, connection, node information or missing search role when providers are unavailable |
| Copy details | `copy-search-details` | Copies the localized failure text without network settings or addresses |
| Open Network | `search-open-network` | No active network or no entry node answered |
| Retry | `search-retry` | Offered for retryable provider failures and partial results |

Age and height ranges, country and locality stay ahead of the multiline interest hint in the filter
grid, so bottom alignment cannot lower the short fields beside that hint. The mutual-match row has
the standard section gap above it. Result names and short Peer IDs remain continuous prose; a
decorative shield-check/shield-question carries the personal-contact verification state without
repeating its long label. Actual full and short Peer IDs receive identifier chunking; the network
wizard's full ID can shrink and wrap at 440 px without changing copied text.

## Found profile

`profile-view` opens from a result card inside Search, which stays selected. Search lists load
only thumbnails; the full photos load here. Field values are claims of the owner and say so;
nothing is shown as verified. Before a match the hint says one message can be sent until a reply.
`profile-view-match`: a mutual like adds the match notice, Like becomes Liked (aria-pressed), and
pressing it opens `unlike-dialog`; confirming sends the unlike, which ends the match for both.
The facts card comes before private detail cards, leading with goals and gender where present.
The summary omits gender to avoid duplication. The title combines the name, compact verification
marker and short Peer ID. One short Peer ID
remains the last fact with a full-ID Copy action. The action row keeps at least the resolved
`--space-3` gap before the Peer ID card and a section gap before the favorite card, while its save
control keeps the standard control-hint gap above the explanation. A zero-gap negative control
rejects the old touching layout.
Contact marks and the safety-number entry describe checking the contact through a trusted channel;
they do not imply that the owner's self-reported profile claims were verified.
Block hides the peer from local search and chats, sits apart from Like as a quiet button under
the fields, and is undone in Settings. It also removes the peer from the Liked you list. A like
that fails to send but stays stored says it goes out later; the catch-up pass retries it. Pass, a
quiet button beside Block, hides the peer from the owner's later search and Liked you lists and
sends no signal. It replaces Like, is not offered while a like stands, and is undone in the same
place (`view-unpass`) or in Settings; chats and mail are not affected. The
desktop command persists the block and stages it for the own devices before trying to revoke issued write tokens through one
node. Search reports whether revocation was unneeded, still pending, or confirmed by that node.
Settings offers Retry token revocation for each blocked peer. After reopening, the network
status is unknown because the acknowledgement is not stored; Retry is available. A successful
node reply is best effort, not network-wide removal.
Share (`view-share`) reuses the Forward dialog, titled Share profile, to send the page's profile
link to an open chat other than that peer's; requests are not offered. In the history and the chat
row the link shows as a Profile button with the short Peer ID; pressing it fetches the verified
profile (`shared_profile`) and opens this page.

| Control | ID | Notes |
| --- | --- | --- |
| Back to results | `view-back` | |
| Photos | `view-photos` | Gallery with thumbnails under it; on a metered or unknown network `view-photo-load` loads the full photo |
| Peer ID | `view-peer` | Short ID |
| Copy | `copy-view-peer` | Copies the full ID |
| Compare safety number | `view-safety` | Opens `view-safety-panel` with grouped `view-safety-number` from both Peer IDs |
| Verified notice | `view-verified` | Shown while the mark holds for the cached profile's devices |
| Mark verified | `view-confirm` | In the panel; opens `verify-dialog` |
| Remove verified mark | `view-unverify` | Replaces `view-confirm`; takes the mark off at once |
| Copy safety number | `copy-safety-number` | Copies grouped digits; attempts to clear after 60 seconds only while unchanged |
| Match notice | `view-match` | Match only |
| Message | `view-message` | `view-message-match` after a match |
| Share | `view-share` | Opens the Forward dialog as Share profile |
| Like | `view-like` | `view-unlike` (Liked) after a match |
| Fields | `view-fields` | Looking for, children, interests, languages |
| Claims note | `view-claims` | Written by the owner; nobody checks it |
| Pass | `view-pass` | Quiet, beside Block; `view-unpass` after a pass |
| Block | `view-block` | Quiet, under the fields. If blocking fails, the profile stays open and its status message suggests trying again. |

`profile-view-safety` is the expanded comparison panel. `profile-view-verified` is the same panel after a
confirmation, and `verify-dialog` is the question before it. The number and rendered QR are derived
from the active identity and the verified contact Peer ID. The QR carries a version byte followed
by both raw Peer IDs in shower/scanner order. Comparing digits, displaying the QR,
importing an image or scanning with the camera does not record a verified
contact. Both scan paths reject foreign codes with a localized result; image
import also rejects malformed and multiple codes. The camera stops on exit and
reports denial or an unavailable device. A real Debian 12 camera check is
pending ([capture notes](desktop-camera-capture.md)).
Only `view-confirm` followed by `verify-confirm` in `verify-dialog` sets the mark; Cancel is
focused and sends nothing. The panel shows progress and a reason for every failure in
`view-safety-scan-status`, and a failure leaves the mark as it was. On success the view shows the
returned fresh profile. An answer for an earlier identity or another open profile changes
nothing on screen. `view-verified` reads the mark through `contact_verified` for the profile
cached in this session, so a card with no cached profile shows no mark, and a cached profile that
lists a new device clears it and raises `chat-new-device`. `unverify_contact` removes the mark with no network and no dialog,
because it only lowers trust and Mark verified restores it.
The `confirm_contact` command is the only writer of the mark: it fetches the signed profile from
every reachable seed, keeps the newest observed version and refuses the identity's own Peer ID,
another owner's profile, a version below one already seen in this identity and network context, a
tombstone, and a run with no answering seed. That check is held in memory, so a restart forgets
it.
The copy button does not change verification state. Its native clipboard hint
and timed cleanup are best effort
([privacy limits](../security/privacy.md#safety-number-clipboard)).

`unlike-dialog` confirms taking the like back.

| Control | ID | Notes |
| --- | --- | --- |
| Cancel | `unlike-cancel` | Left, focused |
| Take back | `unlike-confirm` | Right |

## Chats

Tauri groups, group and group_members return the active identity's authoritative bounded
projections with typed role/state/source, epochs and member cards. Typed commands create groups and
invite links, request joins, add/remove/ban members, change roles and approve pending requests.
Membership operations fetch current profiles and KeyPackages through the active network, then use
the shared exact-retry outbox. Direct unauthorized calls are refused by shared core authorization;
no prepared envelope or WriteToken reaches WebView. The invite URL is the user-facing join
capability, not an envelope. Group and identity request guards keep stale responses from repainting
the current view. Group history merges text messages and system events by actual `arrival_order`
and `event_order`, exposes unknown event kinds neutrally and retains unread mentions. Presenting the
visible current group clears only its reaction unread flags through the shared Store transition;
a hidden window waits until it becomes visible. The overview
creates groups and submits invite links. In the detail, current owners/admins can add members, create
bounded invites and approve pending requests; owners alone can ban members and change roles. Remove
is available for another current non-owner member. Forms retain drafts after safe localized failures,
disable duplicate submission and bind completion to the originating identity, group and request.
Destructive actions require confirmation, invite results use the shared clipboard fallback, and
ordinary members retain the read-only detail. Static group labels are bound through the async
catalogue's data attributes, so they initialize only after fetch; role/state keys are translated
only during member-row render and never read before the catalogue is ready.

The prototype and shipped composer order `chat-attach`, `chat-input`, `chat-stickers`, then
`chat-send`. Paperclip, sticker and send icons have localized accessible names and
tooltips. Empty text hides Send inside a reserved slot, preserving textarea width
and focus; `chat-draft` previews a nonempty draft. Only open conversations show enabled
Attach and Stickers; none, sent/received requests and closed conversations hide and disable
both controls. If hiding a focused media control, focus moves to the message input when it
is writable, without moving the Send slot. A received request still permits a text reply.
An empty none history shows only `chats.firstMessageLimit`; the separate `chat-state.none`
line is hidden so the one-message rule is not repeated. The sticker button opens the
collection manager. Enter submits through the normal validated send
handler; Shift+Enter inserts a line and composing Enter leaves the IME in control.
Sticker image selection and sending remain a separate transport/picker task.
Request rows use a primary flex line for the peer name, compact verification marker/short Peer ID
and a nonnumeric neutral request lozenge, a secondary caption only for presence/mute, and a separate
preview block.
The lozenge wraps as a whole below the name when needed; at extreme narrow/200% geometry it wraps
internally rather than clipping or overflowing the page. Timestamp and unread remain in meta, and
open rows use the same primary/secondary/preview hierarchy without the lozenge. This replaces the
former single bold string plus numeric-badge structure that split the Russian status arbitrarily.

Numeric chat badges share inline-flex centering through setBadgeCount and the prototype's numeric
class pass: one digit is a circle, multiple digits are capsules, and enlarged text grows without
clipping. Section totals for Liked you and requests use neutral surface/text/line styling and stay
visible at zero. Row unread counts retain accent emphasis and a localized Unread messages label;
zero unread has no badge, and the existing read transition removes it from the owning row.

The peer header shows the current thumbnail or letters through the existing peer-photo cache;
the avatar is decorative beside the peer name. Painting uses a detached candidate, so a late photo
cannot replace a new peer or identity. Header text moves below the avatar when needed, keeping
complete short Peer IDs readable at enlarged text sizes. Chat notice action labels wrap within the
available notice width. The whole Chats area is a column flex container whose minimum height includes its heading and
status. The detail and thread consume the remaining space, with `min-height: 0` and an internal
scroll for long history, so the composer stays at the conversation bottom without absolute
positioning. While the detail is visible, the shell carries data-chat-open: it is bounded to the
viewport with a flex content column, and the thread is the only vertical history scroller. The
composer and global statusbar stay in normal flow and visible. Initial open reveals the latest
message; a ResizeObserver preserves the first visible message index/offset during background
refresh and resize, and preserves bottom only when the reader was already there. Back, area and
identity changes remove the state and observer. Other screens keep ordinary document scrolling.
The thread is transparent over the intentional body `--bg`; the editable
composer uses `--surface`, `--text` and `--line` at full opacity. Sending and closed states use
textual cues as well as disabled controls. A peer or history-state change clears obsolete refusal
semantics, while an unchanged draft keeps its current error until the next input or send.

`chats`: the active identity's chats only; there is no shared inbox. Overview status is written
only while the overview is visible; an opened conversation cannot be overwritten by a late mailbox
or liked-you response. Back restores the freshly calculated empty/count/offline result and Network
recovery where applicable. **Liked you** lists
received likes; liking back makes a match. **Message requests** come from non-matches; the sender
learns nothing until a reply. The Linux screen now renders ordered, pair-wide local requests
and conversations with a short Peer ID, a bounded latest-item preview, original message
time when present, and local unread count. The common core supplies the preview's body kind,
forwarded state, timestamp and text (at most 80 extended graphemes and 512 UTF-8 bytes,
including its omission marker). Text wraps in the row without visual clipping; photo, sticker,
shared-profile, empty and deletion kinds receive localized labels. Opening the conversation
shows the unchanged full message history. Request rows carry an explicit message-request marker
until a reply or match opens the conversation. In history, HTTP(S) text remains inert while a
caption shows each parsed full host, with IDNs in punycode and no remote preview. It shows local
rows after mailbox refresh even if that refresh or the network-backed **Liked you** lookup fails.
Opening a row shows its current message history and marks incoming messages read on this device; Back returns to the list.
Consecutive messages from one author within 15 minutes and one local day form presentation groups.
Localized day separators mark date changes; incoming author/verification appears only at group start,
and own alignment replaces repeated You. Visible timestamps use locale-aware short time, while each
`time.dateTime` retains the exact instant and pending messages invent no date. Grouping changes only
presentation: message IDs, history order, action targets and scroll anchoring are unchanged.
The Linux detail now lets a received request reply and an open conversation send text.
A sent request shows a disabled composer until the peer replies or a match opens the chat.
A first message to a peer with no KeyPackage on the node keeps the draft and says to try later.
A send error keeps an unstaged draft; if the text was already staged locally, the UI shows it
in history and reports pending delivery. Known refusals retain distinct safe text: an unpublished
own profile asks for publication, an unlisted own device asks for device review, and peer, network
and clock failures keep their specific recovery. An own-unpublished refusal also offers Review
and publish through the existing preview. After an actual publication event, only the same identity,
peer and untouched first-message state restores the preserved draft; newer text or an identity
switch discards stale recovery. Returning never retries automatically. Refused sends use
`role=alert` and the danger class; sending, queued and sent return to ordinary status without
exposing raw storage errors. A verified Found profile's Message action opens an
empty first-message detail; after one send it becomes a sent request and disables the composer.
A received photo shows its local preview over a caption with its type, size and, in the last day
of the 168-hour node retention, the time left of the original, unless this computer keeps it. Without a preview, or with one that
cannot be decoded, the caption stands alone. Before the conversation is accepted, a preview stays
blurred until Show photo. Photos offer no edit, delete or forward. Download original fetches it on a tap and shows it at
up to 480 pixels. An opened original stays sealed on this computer while Keep is enabled, within
Settings → Photos' numeric MiB budget, the longest unopened leaving first, and such a
photo opens by itself in any download mode, past the retention too. A lower limit asks first, then
erases what no longer fits at once; Clear chat erases the chat's originals.
Production reactions use a hover/context-menu picker with the six approved Unicode choices in order;
the footer groups counts in that order, highlights the local user's active reactions and expands to
reactor names or short IDs. Picker actions announce Add/Remove with the localized emoji name, while
aggregate labels announce name, count and reactors. Pending reactions remain marked and never claim
peer receipt. No double-tap shortcut is offered.

Applicable messages expose one keyboard-focusable More button and a right-click context menu for
Edit/Delete/Forward. Menu items keep the original message target, support arrow/Home/End keys and
restore More focus on Escape. Outside, Back, area and identity changes dismiss the menu; selected
text retains its native context menu. A transient fetch failure offers a retry; an original no node holds shows "No longer available", and one that
fails its checks "This photo cannot be shown". These two permanent outcomes offer no retry. In an open chat with an accepted person, originals
also download by themselves under Settings → Photos: unless the network is metered or unknown (the
default), always, or only on request. A switch to an unmetered network picks up what waited at the
next mail pass. The composer sends one photo at a time. The separate editor and gallery use the
[profile photos](profile-photos.md) contract. An own, live text can be edited; the dialog
starts with its current text, keeps an unstaged draft on failure, and shows a pending delivery
status when the edit was staged locally. Delete is available on live own text only; confirmation
warns that the peer, nodes, other devices and backups may keep copies. The local history shows a
terminal placeholder after deletion, including when network delivery remains pending. Own
messages show persisted compact markers: a clock for pending, one check for accepted-by-node and
a check/device for received-by-one-device. Each has a full localized accessible name and
pointer/keyboard explanation. Node acceptance does not imply peer delivery, and none claims the
message was read. A live own text covered by the peer's read receipt shows a double-check Read
marker instead. The label appears only if
the peer turned receipts on, so its absence says nothing; see
[read receipts](read-receipts.md). Opening a chat counts as reading only while the window is
visible.
Received forwarded text has a Forwarded label in history and the Chats list preview; the author
shown is the verified MLS sender. The desktop forward command validates a live source text and
an open target conversation before sending. Forward opens a picker of other open chats, allows
Cancel without staging, and shows a queued status if the network fails after local staging. The
command returns the committed message ID with any queued delivery error; only a rejection is a
pre-commit refusal, so queued work is never resubmitted and history is not used to guess it. The
open chat refreshes after the minute catch-up pass, including receipt-only changes. Clear chat asks
for confirmation,
deletes this computer's history, keeps the conversation row and shows a local-only note. Block
is available from a request or open chat: it hides the peer locally at once and reports whether
network token revocation is pending. The Rust desktop commands expose history, send text, Clear
chat and mark read for the active identity.

| Control | ID | Notes |
| --- | --- | --- |
| Liked you | `chats-liked` | With count |
| Message requests | `chats-requests` | With count |
| Conversations | `chat-list` | Rows `chat-1`, `chat-2`; `chat-muted` marks a muted peer's row; a row leads with the peer's first thumbnail while their profile is in memory, otherwise the letters, and shows "Active recently" for a match |

`chat`: one conversation with a match. The prototype's peer avatar and profile link remain planned.
A peer is shown by the local name if it has one, else by its public name with a shield-check or
shield-question and the short Peer ID, else by the short Peer ID; the full ID stays in the title.
The SVG is decorative, while the marker's accessible name and pointer/focus explanation retain the
full personal-contact/trusted-channel meaning. This holds in the list, header, messages, search cards
and profile view. Native forward option text retains the full plain label because HTML options do
not contain SVG fragments. A
public name needs the peer's
profile in the in-memory cache, so after a restart it returns with the next search or chat fetch.
"Active recently" is shown under the peer, and no online or last-seen time is shown. The current Linux message
status is pending, accepted by a node, received by one peer device, or read when the peer sent an
opt-in read receipt. An edited message says so, a deleted one leaves a
placeholder, and Edit and Delete apply to live own messages with best-effort delivery.
`chat-first`: to a non-match, one message is sent and the composer stays disabled
until a reply or a match. `chat-closed`: an unlike ended the match, so the composer is disabled,
own messages offer no Edit or Delete and the notice says a new match reopens the chat; the
history stays until Clear chat, and the unliker's own copy is already gone. `chat-request`: an incoming message from a non-match, with Reply through
the composer or Block. `chat-new-device`: a profile no older than the newest one seen lists a device
that was not there, whether or not the contact was ever verified. The first profile seen of a
contact only records its devices. The store clears any mark and raises a per-contact flag in one
statement, so the notice survives a restart, and only `chat-new-device-ack` or a new verification
ends it; the chat stays usable meanwhile. Acknowledging does not restore the mark. A legitimate
link and a stolen key look the same, so a link does raise the notice; the devices count as seen
when it is raised, so several links before the user looks show one notice and a read of the same
profile raises none. A device that a newer profile removed is new again when it returns. The page
reads
the flag through `contact_new_device` when a chat opens and on each mail pass; a failed read keeps
what is shown. An older profile changes nothing, and an answer for another chat or an earlier
identity shows nothing. Acknowledgement busy state and completion belong to the exact chat opening:
an older completion cannot enable a newer request's button, hide its notice or move its focus,
including reopening the same peer. The current opening admits one acknowledgement at a time;
after its completed reopen, focus moves only if that opening still owns the view.
The check runs only once a fresh profile reached this session's cache from search, a send or a mail pass.
"Anna is typing…" shows for 10 seconds after the last typing signal, only
over a direct path.

Production and the prototype attach peer actions to chat-head through More. The disclosure has
`aria-haspopup=menu`, aria-controls and synchronized aria-expanded; opening focuses the first
available item, Arrow/Home/End keys navigate, Escape restores More, and outside click, Back, area
or peer/history changes close the menu. Choosing an item closes the menu before its existing
handler runs, so confirmation dialogs return focus to More. A none history offers only Block;
open offers Rename, Mute, Clear, Forget shared packs and Block, with Block last.

Why: the maintainer chose the prototype-consistent menu over a visible action row to keep actions
attached to their peer and bound narrow/200%-text layouts without five wrapping labels.

| Control | ID | Notes |
| --- | --- | --- |
| Back | `chat-back` | |
| Peer | `chat-profile` | Opens the found profile |
| Presence | `chat-presence` | "Active recently" |
| More | `chat-more` | Opens `chat-menu`; complete labels wrap, above the sticky bar and below navigation/dialogs |
| Name this contact | `chat-rename` | In the menu, opens `chat-rename-dialog` |
| Clear chat | `chat-clear` | In the menu |
| Mute notifications | `chat-mute` | In the menu, reads Unmute notifications while muted |
| Forget shared packs | `chat-forget-packs` | In the menu, opens its confirmation |
| Block | `chat-block` | In the menu |
| First-message notice | `chat-first-notice` | `chat-first` only |
| Closed notice | `chat-closed-notice` | `chat-closed` only |
| New-device notice | `chat-new-device-notice` | `chat-new-device` only; stays until acknowledged |
| I understand | `chat-new-device-ack` | Ends the notice, keeps the mark off |
| History notice | `chat-linked-notice` | `chat-linked` only: every chat of a device that joined by a link, which reads it from that moment |
| Request notice | `chat-request-notice` | `chat-request` only |
| Block | `request-block` | In the request notice |
| Message actions | `msg-menu` | Edit and Delete on own messages |
| Delete | `msg-delete` | Opens `delete-dialog` |
| Typing | `chat-typing` | |
| Message | `chat-input` | |
| Attach photo | `chat-attach` | Visible and enabled in open conversations only; picks a JPEG or PNG and sends it at once. It goes without its metadata, at most 2560 px, and a refusal stays in the composer status |
| Stickers | `chat-stickers` | Visible and enabled in open conversations only; opens the collection manager |
| Send | `chat-send` | Disabled while the box is empty |

Sending a photo keeps the text draft on success, queued delivery and refusal.
A reply from a superseded chat/identity cannot change the current composer's draft
or status; opening a different peer clears the old draft as usual.

`chat-clear-dialog` confirms Clear chat: contact name and full Peer ID precede the consequences.
Separate localized paragraphs explain local removal/the peer's copy and cancellation/saved packs;
the later-message warning follows them. Messages/originals are removed from this computer only,
the peer keeps theirs, cleared messages do not return, and unsent messages and pending pack requests are cancelled. Saved packs stay
([contract](message-edits-and-deletion.md#clearing-a-conversation)). `chat-cleared`: the
same chat, empty, with a note; the match and the chat row stay.

| Control | ID | Notes |
| --- | --- | --- |
| Contact name | `chat-clear-name` | Plain text before identifier and consequence |
| Full Peer ID | `chat-clear-peer` | Shared identifier, labelled by `chat-clear-peer-label`; raw copy unchanged |
| Cancel | `chat-clear-cancel` | Initial focus, returns to opener |
| Clear chat | `chat-clear-confirm` | Explicit destructive action |
| Cleared note | `chat-cleared-note` | `chat-cleared` only |

`chat-rename-dialog` sets a name only this identity sees; it is stored locally and never published
or sent. It replaces the public name everywhere, and an empty field removes it. A name of more than
64 characters or with hidden symbols is refused with an explanation.

| Control | ID | Notes |
| --- | --- | --- |
| Name | `chat-rename-input` | Starts from the local name |
| Cancel | `chat-rename-cancel` | Left |
| Save name | `chat-rename-save` | Right |

`delete-dialog` confirms deleting an own message for both; deletion is best effort.

| Control | ID | Notes |
| --- | --- | --- |
| Cancel | `delete-cancel` | Left, focused |
| Delete | `delete-confirm` | Right |

## Linking this computer

The new computer needs an identity and a network before it can show a code, because a network
belongs to an identity. **Link to an identity I already use** therefore makes an ordinary identity,
then opens `wizard-network-link`: the network step without the Peer ID, as that identity is about
to go, and with Cancel (`link-network-cancel`) in place of Skip, which keeps that identity as an
ordinary one. **Link this computer to another identity** in Settings skips both and
uses the current network, which is why setup opened from an open identity has no link button. It
sits with the identities, not in Devices, as an unpublished identity has no Devices card.

`link-show` shows the code as a QR code and as text and waits five minutes. `link-offline` is the
same page while no node answers. `link-expired` drops the code and offers a new one: nothing was
shared. Cancel, here and in these two states, leaves the identity the wizard made, ready to use.
`link-finishing` follows when the record arrives and has no Cancel, as the key is already here: a
Cancel that lost the race to the record lands here too.
`link-done` names the identity joined and says chats start now. `link-done-pending`
adds that the network has not accepted this computer yet; the app keeps trying while it is open.
The identity the wizard made is erased at this point, and it was never published.
When linked-device recovery has ambiguous local and verified remote profile fields,
a Review profile setup action opens a comparison dialog. Every differing field requires an explicit
On-this-computer/Verified-network choice before preview or save. Full values and photo references
stay visible when a thumbnail is unavailable. Saving creates only a local draft; Finish device
setup is a separate action. Changed context or an uncertain result requires a fresh comparison,
never a blind retry.

| Control | ID | Notes |
| --- | --- | --- |
| QR code | `link-qr` | Same text as the code; desktop cannot scan it yet, a phone will |
| Copy | `copy-link-code` | |
| Link code | `link-code` | `dyapp-link:1:…`, wraps |
| Status | `link-status` | Polite live region: waiting, no node, expired, finishing |
| Cancel | `link-cancel` | Not in `link-finishing` |
| Show a new code | `link-new` | `link-expired` only, primary |
| Identity joined | `link-peer` | Avatar and short Peer ID |
| Not accepted yet | `link-pending` | `link-done-pending` only |
| Open identity | `link-open` | Primary |

Owner-side delivery failure is also uncertain: earlier encrypted parts may already be in the new
device mailbox. The existing full-control confirmation is required before sending. `device-send-error`
returns to the original code, asks the owner to check the new device and offers a new explicit attempt;
it never promises nothing was sent or that received data was rolled back.

## Settings and removal

The desktop prototype's `settings` root is a seven-category hub: Account, Appearance, Privacy,
Notifications, Photos, Node and About. States `settings-appearance`,
`settings-privacy`, `settings-notifications`, `settings-photos`, `settings-node`,
`settings-account` and `settings-about` show one category. Privacy links to separate
searchable `settings-blocked` and `settings-passed` lists. Account links to
`settings-identities-screen` and `settings-devices`. The shipped client implements
this category navigation with separate collection panes and immediate switches. Settings Back is a
leading quiet control with a decorative left chevron: production keeps its button state machine,
while prototype keeps real href links. Right alignment is rejected. The seven destination headings
repeat profile, palette, shield, bell, photo, network and info to the left of unchanged accessible
names. Production installs those icons after `stringsShown` has replaced heading text, so locale
initialization cannot discard them. Nested identities, devices, blocked, passed and views have no
forced new icon because no clear established mapping exists.
About adds installation-wide update controls: 6/12-hour, daily or weekly intervals, Check now and
an inline Open release/Later notice. The shared checker owns cadence and trusted state, so failed
checks retain the previous snapshot. Availability and the interruption are distinct: dismissing the
notice never clears Settings availability. Release actions use only the core-offered official page
and never install or execute an update.
Collection panes search local names/IDs (device keys for Devices), mount at most 32
rows, expose Previous/Next/Refresh and show neutral secondary-metadata total badges on their
entry buttons. One visible character uses a circle, multiple characters a capsule; known totals
use locale-aware grouping, and a failed read shows ? while the entry accessible name says the
collection label and localized “total unknown”. Filtering and pagination never replace the full
collection total with the visible row count. Neutral surface/text/line styling distinguishes these
totals from accent unread badges. Paging bounds DOM work; native list commands still return their
complete local data.
Block/pass hints distinguish moderation private to the owner from device-local preferences:
these choices synchronize among linked owner devices without notifying the affected person.
They do not promise immediate delivery; the blocked pane retains the separate token-revocation
readback/retry warning.
The prototype and shipped Photos panes label the download radio group
“Download originals in an open chat”. The shipped Photos pane
uses a Keep switch, numeric MiB budget, measured usage, Refresh and confirmed Clear;
uncertain failures require readback before another write.
Immediate binary settings use switches; theme and language default to System.
Language uses a menu because the supported catalogue can grow beyond five choices; the
current number of translations does not make it a permanently bounded radio group. Its English
system-language choice reads “System”; the stored value still follows the OS language. Photos
uses a Keep switch, numeric MiB budget, usage and explicit Clear. The sticker collection
has its own `sticker-manager` screen in `stickers-*` states. The prototype composer's
`chat-stickers` opens `sticker-picker-ready`, with `sticker-picker-empty`,
`sticker-picker-recent`, `sticker-picker-loading`, `sticker-picker-error` and
`sticker-picker-sending` variants. The picker has pack-choice buttons, eight labelled image
buttons, paging, Cancel and Manage packs. This selection dialog has no default button:
choosing a sticker is the main action; Manage packs is secondary. Its `sticker-picker-manage` opens the collection.
Pack-removal confirmations keep the full 64-character ID copyable without added
line breaks; shipped and prototype views use the shared identifier chunk presentation.

The shipped button opens the picker too. Pack choices page at 32 records and image/recents
pages contain at most eight safe thumbnails. Pack navigation has Previous packs/More packs;
the image navigation has Previous/Next. Closing invalidates callbacks, returns composer focus
and preserves the text draft. Manage packs returns to a fresh picker after Cancel/Escape.
Sending leaves a queued message in the common outbox; its delivery status remains in the thread.
Each import chooser uses its own hidden file input and opening-bound callback; a late selection
from an old window cannot acquire the reopened window's owner.

Received sticker prototype states are `chat-sticker-image`, `chat-sticker-fallback`,
`chat-sticker-pending`, `chat-sticker-downloading`, `chat-sticker-failed`,
`chat-sticker-quota` and `chat-sticker-saved`. They distinguish loading one image from adding
its pack, preserve a readable fallback, and expose Retry, Request fresh copy, Stop waiting
or Manage packs where useful. The image has no bubble; the pack stays until removed.
The prototype uses local canvas drawings solely for geometry. The shipped client now draws
native safe pixels with viewport-driven loading, explicit Load sticker, readable fallback and
own Delete; message images have no bubble and stay within 192 pt. In an open chat, Add pack
stages a durable request and starts the existing mail pass. Status/recovery actions bind the
selected message and observed request attempt; quota/storage recovery opens the collection.
The additional prototype states `chat-sticker-checking`, `chat-sticker-fetch`,
`chat-sticker-storage`, `chat-sticker-storage-idle`, `chat-sticker-missing`,
`chat-sticker-read-error` and `chat-sticker-request-error` cover the typed failures and uncertain
actions. Quota/storage recovery reuses the collection manager.

The shipped and prototype identity, device, blocked and passed collections share the local
presentation component: labelled search, 32-row pages, Previous/Next, Refresh and total counts
on settings entries. Filtering preserves each row's original action target. Read failures and
empty results have distinct live status messages. The prototype uses fixture records and keeps
the original row nodes so dialog openers and return focus survive filtering and paging;
network and identity operations remain in the shipped controller. A view change invalidates
pending prototype refresh results, including leaving and returning to the same screen.
Refresh admission and completion synchronously consume pending navigation mutation records, so
queued results cannot slip through before the observer callback runs.
Collection tables retain explicit table, row group, row and cell semantics when their visual
layout reflows. Confirmation text and actions wrap within the modal without changing warnings,
required confirmation or the default action.

Privacy settings are local to the identity and never published. Defaults: no profile
views and no read receipts sent, typing shown, presence to matches, notifications on. Turning
sending off never stops receiving.

| Control | ID | Notes |
| --- | --- | --- |
| Identities | `settings-identities` | Avatar, short Peer ID, Active or storage kind |
| Remove | `settings-remove`, `settings-remove-2` | Per identity row; the client has it in the active row only, removing another identity is planned |
| Add identity | `settings-create` | Under the no-backup line |
| Link this computer to another identity | `device-join` | Below it; opens `link-show` |
| Devices | `devices` | Short device key per row, this computer first and without Disconnect; the hint says what a disconnected device can still do; hidden while the identity lists no device |
| Disconnect | `device-disconnect` | Per other device, opens `disconnect-dialog`; the app numbers the IDs `device-disconnect-N` |
| Link a new device | `device-link` | Opens `device-code-dialog` |
| Device status | `devices-status` | Polite live region: `devices-sent`, or that a device was disconnected |
| Blocked people | `blocked` | Avatar and short Peer ID per row |
| Retry token revocation | Implemented in desktop UI | Per blocked row; status is announced below the list |
| Unblock | `unblock-1` | Per blocked row |
| Passed people | `passed` | Avatar and short Peer ID per row |
| Undo pass | `unpass-1` | Per passed row |
| Theme | `theme-system`, `theme-light`, `theme-dark` | System by default |
| Language | `language` | |
| Send profile views | `send-views` | Off |
| Send read receipts | `send-read-receipts` | Off |
| Show typing | `send-typing` | On |
| Active recently to | `presence-matches`, `presence-nobody` | Matches by default |
| New messages and likes | `message-notifications` | On: a notice when mail arrives and the window has no focus; a click shows the window. Linux only so far |
| What a notice shows | `notice-content` | Three immediate radio choices: "New message" only, sender name, or name and text. Disabling notices disables the group and preserves its choice. Requests and likes stay fixed |
| Run a node | `node-enabled` | Off |

The prototype includes nine forwarding states for text-only selection, loading, empty/error,
admitted submission and sent/queued outcomes. Source selectors and retired openings cannot act on
a replacement. Cancel and Escape wait for admitted submission to complete, matching the native UI;
the keyboard audit uses a controlled completion signal before its ordinary focus/restore walk.
No original-author verification or attachment/sticker forwarding is implied.

A failed disconnect can follow mailbox closure or profile publication: it does not mean rollback.
The dialog reports unconfirmed, possibly partial completion and offers explicit retry for the same
device. Only an acknowledged revoke reports success; an absent list row is not that acknowledgement.

`remove-dialog` names the identity by avatar, short Peer ID and kind, then the full ID, withdraws
the profile with a tombstone and deletes the key with this identity's chats, matches and likes on
this computer. `remove-offline`:
withdrawal has not been confirmed, so the dialog offers Retry or Remove anyway and warns that the
profile may remain searchable until nodes expire it. Retention is operator-configured and another
device can renew publication; local removal never guarantees disappearance within a fixed deadline.

| Control | ID | Notes |
| --- | --- | --- |
| Peer ID | `remove-peer` | Full ID |
| I understand this key cannot be recovered | `remove-confirm` | Required |
| Cancel | `remove-cancel` | Left, focused; `remove-cancel-offline` when offline |
| Remove identity | `remove-action` | Right |
| Retry | `remove-retry` | Offline only; default action |
| Remove anyway | `remove-anyway` | Offline only |

`revoked-dialog` appears over the next state, the picker or the wizard, when a catch-up found that
another device of the owner revoked this one. The identity is already gone: the node refused the
mailbox and the owner's newest profile dropped this device. It asks nothing, because the owner
decided on the other device, and says why the identity left this computer.
This unsolicited dialog has no opener: Escape closes it and focuses the heading
of the next screen (picker or wizard). Other dialogs restore their opener.

| Control | ID | Notes |
| --- | --- | --- |
| OK | `revoked-ok` | Focused, closes the notice |

`device-code-dialog` takes the code the new device shows, by paste; a desktop camera scan of a
link code is planned. `device-code-error` is an expired code and `device-code-bad` text that is
no code. Continue opens `device-confirm-dialog`, which says what full control means and sends
nothing until it is confirmed. `devices-sent` follows: the new device appears in the list when it
finishes. A send that fails returns to `device-code-dialog` with the code kept and the cause in
`device-code-problem`, which also says when no node answered.

| Control | ID | Notes |
| --- | --- | --- |
| Code from the new device | `device-code` | Focused |
| Expired | `device-code-problem` | `device-code-error`, or no node took the record |
| Not a code | `device-code-invalid` | `device-code-bad` only |
| Cancel | `device-code-cancel` | |
| Continue | `device-code-next` | Primary |
| Cancel | `device-confirm-cancel` | Left, focused |
| Give full control | `device-confirm-action` | Right |

`disconnect-dialog` names the device by short key. It explains chat revocation and contact-visible
departure without promising deletion of copies already held by that device. In particular, legacy
root identities retain local data; remote erasure is never a guarantee against a copied key or a
modified client. `disconnect-offline`: no node took the update, so nothing changed and the action
reads Retry.

| Control | ID | Notes |
| --- | --- | --- |
| Device | `disconnect-device` | Short key |
| No node answered | `disconnect-problem` | `disconnect-offline` only |
| Cancel | `disconnect-cancel` | Left, focused |
| Disconnect | `disconnect-action` | Right |
| Retry | `disconnect-retry` | `disconnect-offline` only |

## Why compact verification markers

The maintainer approved shield-check/shield-question icons on 2026-12-29. One structured
`peerLabelContent` helper renders the public-name state; `peerName()` remains the full plain-text
API for accessibility and confirmations. Local contact names, unknown verification and short-ID
fallbacks show no marker. The icons inherit text color, so meaning does not depend on color alone.

## Why these badge shapes

The 10 px status dot and 28 px Remove target sit above sibling content with surface halos, so the
photo cannot hide their state or activation area. Remove exceeds the 24 px WCAG target minimum;
danger fill with a surface cross supplies at least 3:1 control contrast. [Atlassian avatar](https://atlassian.design/components/avatar/)
and [Material badges](https://m3.material.io/components/badges) use the same corner-anchored
status vocabulary. Rejected alternatives are an inset button that hides thumbnail content and a
separate toolbar that spends more layout and moves the action away from its owner.
