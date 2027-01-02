# Android client

After an interruption, opening the app resumes proof or publication for the selected ID when the
saved confirmation still applies. The profile editor offers **Cancel pending publication** while
the request can still be cancelled, before dispatch starts. After recovery succeeds, the editor
shows the accepted version and signed public fields without replacing ongoing edits.

Launch requires Android 12 (API 31) or later. Older or unknown OS versions stop before native and
network initialization. The release checklist reviews this offline baseline on every release.

**Settings → Privacy → [Your privacy in dyapp](privacy.md)** opens the guide in your browser.
Recent-apps screenshots are always hidden. On Android 12/12L, screenshots are always blocked;
on Android 13+, **Settings → Privacy → Block screenshots** controls them independently and is off
by default. The update check uses the fixed official feed without identity data. An accepted
`minimum_version` above the installed version replaces the app with an update route; invalid or
unavailable new policy creates no new block, while the previous authenticated requirement remains
offline.

In **Settings → About**, **Report a problem** opens the GitHub issue form in your browser.
Diagnostics shows received and sent payload bytes for the active ID and
the message-store size. Refresh rereads the measurements.

Startup waits for the saved app-lock choice behind a protected loading screen. An unreadable
choice keeps the app locked; profile setup and private content are not shown while it is pending.
Skip waits for the saved choice. A failed save does not grant access, and a PIN or biometric lock
configured while setup was open remains active. Initial PIN and biometric choices atomically
refuse to replace existing protection in the shared core. PIN, biometrics and Skip share one
pending setup admission; OFF settings likewise serialize PIN and biometric changes. Failures
show feedback and reread the saved mode rather than assuming an unprotected state. Protected
replacement remains a separate freshly OS-authorized path tied to the current settings route.
Linking another device, revoking a device and removing an ID also require fresh Android device-owner
authentication immediately before the native operation. Cancelling or refusing the prompt changes
nothing. Retrying a failed withdrawal and choosing **Remove anyway** each require a new prompt.

On first run, **Receive my existing profile** explicitly creates this phone’s initial ID,
then opens network setup. Check and activate the same network as the other device; this step cannot
be skipped for receiving. Cancel keeps the created ID and any saved network draft.
After network activation the receiving screen waits for **Create link code**. Restoring the page
does not create another ID or code. After successful linking, the core removes only an unused
wizard ID; other saved IDs stay.

**Settings → Account → Receive a profile** starts a code only after **Create link code**.
Configure the network first and approve the code on the device that already has the profile.
The receiving screen retains its original attempt across leaving the page or activity recreation.
Source and received Peer IDs, the link code and a known destination ID have distinct labels and
monospace groups. Their Copy actions keep the exact raw value, without display spaces.
**Stop waiting** cannot undo an installation already admitted by the core. A failed or unknown
installation shows its original boundary and, when known, destination; review stored profiles before
closing the result. **Return to app** rereads the current selection. Receiving alone does not confirm
device enrollment or private-data synchronization: **Finish device setup** explicitly completes the
original pending link through the core without publishing edits. Review, revocation and uncertain
authorization are distinct refusals; they do not offer ordinary retry. Backend failures retain the
original review for explicit retry. When field review is required, **Load a fresh comparison** shows
complete local and verified-network values. Choose each differing group explicitly; nothing is
preselected. Photo thumbnails have inspectable original references and a retry for unavailable
pixels. **Preview chosen values** does not save; returning preserves the choices. A rejected preview
keeps its explanation beside the recovery controls and focuses the safe return action. **Save chosen fields**
saves a local draft, then **Finish device setup** remains a separate action. An unconfirmed save
requires another fresh comparison. Recovery for older private-state imports and renewed owner
authorization for uncertain enrollments are deferred beyond v0.0.1.

On the phone that already holds the profile, open **Settings → Account → Devices → Link a new
device…** and paste the receiving device’s complete code. **Continue** only prepares confirmation;
it sends no private data. Check the displayed original ID and recipient code, read the
full-control warning, and approve only a device you hold and a link you started yourself.
**Give full control** explicitly sends encrypted profile data. While sending, Cancel and Back are
disabled. **Sent** confirms sending; the new device must still finish receiving and setup.
An unconfirmed send may already have delivered some encrypted parts: check the receiving device
before explicitly retrying. A later expired code does not undo an earlier partial transfer.
New operation feedback scrolls into view without moving focus from the safe dismissal action;
long codes and the full warning remain available in the same scrollable body.
Leaving the screen or switching profiles cannot redirect an admitted operation to another profile.

**Settings → Account → IDs on this device** and **Settings → Privacy → Blocked / Passed** lists have
local search, entry counts, page navigation and **Refresh list**. Search checks complete local
identifiers and Peer IDs without downloading profiles. A page
contains at most 32 entries. Changing ID or reopening the list clears its search/navigation.
Failed refreshes retain the last known list; unblock, revocation retry and undo-pass keep their
existing meanings.

In the profile editor, add public interests one at a time or paste a list with one interest per
line. The whole paste is accepted together within the limits shown below the field. Remove items
individually and save the draft to persist the list. Saved publication previews and loaded profiles
show the canonical list. When reached nodes offer it, Search shows an **Interest** filter for
one complete tag. Case and Unicode normalization follow the common core; commas and semicolons
remain part of that tag. Blank input means any interest. Invalid input must be corrected before
searching; a filter hidden by a later sample does not constrain that query. **Load more results**
continues the current search when a node has more pages, keeping verified profiles already shown.
Tap **Search** to apply changed filters to a new query.

If a local list cannot display a page, go back and reopen the list.
If the ID list in Settings cannot be read, tap **Refresh list**. If the ID switcher
cannot read its list, close and reopen the switcher.
If the app cannot complete the checks before removing an ID, nothing is removed. Close the
dialog and try again. When removing an ID with a published profile, the app first tries to withdraw the profile. If withdrawal cannot be
confirmed, you can retry, cancel or explicitly remove it anyway. Local removal does not guarantee
immediate disappearance from search or a fixed expiry date: nodes expire records under their
retention policy and another device can keep the profile published.

If an ID change completes but its persistence cannot be confirmed, **Result** explains
that result. **Continue** keeps the current route and does not repeat the operation. After restarting,
check which ID is selected.

Who can see what about you: [Your privacy in dyapp](privacy.md).

**Settings → Privacy** saves profile-view, read-receipt and typing choices independently.
Unknown or pending values cannot be changed; after an unconfirmed result, **Read setting again**
rereads storage before allowing another change. Switching ID retires the old controls.
Profile views are off by default. When enabled, showing another person's actual profile page
attempts one encrypted view per peer per UTC day. Lists, profile/photo refreshes and saving a setting
do not send views. Leaving the page retires unadmitted work; a committed signal may still deliver
through the normal outbox. A pre-commit failure is not queued; reopening the page can try again.
**Settings → Privacy → Viewed you** shows locally received views even when your own sending is off.
Dates have UTC-day precision, not an exact viewing time. Search and paging stay local; only
**Open profile** loads a profile. Blocked, passed and closed-chat peers are hidden. A failed refresh
keeps the last known list and offers another read.
Typing is deferred until a direct client path exists; its saved preference does not send typing
through mailboxes.

A chat's **Name this contact** sets a private contact name for this ID. The name is shared
with your linked devices when they synchronize, and is not shown to the contact. An empty name
removes it; Cancel changes nothing.

Other people's profile pages offer **Save privately** and **Remove from saved**. The mark is stored
for the active ID and shared only with its own devices; it sends no like or notification to
the profile owner. While loading or saving, the action waits for native completion. A read failure
offers Retry before any change. Your own profile has no save action.

In **Search**, **Show saved profiles** opens the private list using local IDs and cached names.
Opening a row then fetches that profile through the ordinary profile page, with its loading and
retry states. **Remove from saved** removes only the private mark and works without fetching the
profile. **Refresh saved profiles** rereads the local list; a failure is shown instead of an empty
list. Pending removal disables row actions, and ID replacement discards the old presentation.

Chat rows and the open chat heading show **Active recently** only for matches with a fresh
received presence signal according to the common core. Refresh removes expired marks; a failed
read hides them. There is no exact last-seen time. The unlocked app announces recent activity to
allowed matches when resumed or an ID opens, subject to the core hourly limit. Mail refresh
never announces activity. **Settings → Privacy → Show recent activity to** selects **Matches**
or **Nobody** for this ID on this device. Nobody stops new signals; already sent marks may
remain for up to two hours. Received activity remains visible. Enabling takes effect on the next
foreground opening. Failed settings reads or saves require retry before another change.

Long-press a live text, your own or received, and choose **Forward**. Pick another open chat;
search and page controls keep the list bounded, and the chosen complete Peer ID stays visible.
Confirm **Forward**, or Cancel without sending. Photos, stickers and deleted texts cannot be
forwarded. A successful or locally queued forward opens the destination chat; its message status
distinguishes pending delivery from node acceptance. It never claims the peer has read it. A refusal
keeps retry available and does not consume your composer draft. Sent and received forwards carry
the Forwarded marker and show the forwarding person as sender, without an original-author claim.

Sticker history shows the first image frame with its original proportions and an accessible
emoji/pack label. Automatic image loading follows the shared download policy. **Load sticker image**
requests it explicitly; unavailable images and retryable errors are distinguished. **Settings → Photos → Saved sticker packs** opens the collection. Import a TAR explicitly,
refresh from the first page or move to the next page. Unreadable packs remain visible; removing a
pack asks you to confirm its full Pack ID. Chat history and other-device copies stay. Failed or
unconfirmed changes require refreshing the list before retrying. Received sticker messages offer
pack requests and the retries currently allowed by the core. Stop waiting stops local acceptance;
already queued requests cannot be recalled. Manage opens the saved-pack list. A successful request
means local queuing, not delivery; mailbox refresh updates its status. **Stickers** in an open chat
opens saved packs and recent choices. Back and Next navigate bounded pages; Refresh retries reads.
Choose a thumbnail to send one sticker while keeping your text draft. Cancel returns to the composer;
Manage packs returns to a fresh picker when closed. Closing a pending send cannot recall it.
**Forget shared packs** in the chat revokes this contact’s permission to request previously
shared packs from this device. Saved packs, messages and replies already accepted by a node remain.

Long-press your own sticker, choose **Delete** and confirm. It disappears here and asks the peer
app to delete its copy; copies saved elsewhere may remain. Saved packs stay. Cancel before
confirmation changes nothing; closing an already started deletion cannot recall it.

Long-press a text, photo or sticker to open its six-emoji reaction picker alongside any existing
message actions. Select an emoji to add it and select your active emoji again to remove it. Counts
and reactor names appear below the message; pending and failed submissions are shown without
claiming peer receipt. The same picker works for live texts in metadata groups. Deleted texts offer
no picker. Clear chat removes local reaction rows.

Chat photo messages appear in core history order. Incoming previews from people without an open conversation stay blurred until **Show preview**; showing a preview does not download the original. **Download photo** explicitly fetches the original, including on metered networks. Accepted chats also apply the core automatic-download policy and reevaluate it after network changes. Missing originals show an unavailable message; other failures keep retry available. The last-day retention hint is an estimate; a sealed local copy may remain available. In an open chat, **Attach photo…** uses the system picker. The app prepares a bare JPEG and shows its preview for confirmation. Cancel sends nothing; upload refusal retains the prepared photo for retry, while a saved queued send clears it to avoid duplicate delivery. Settings → Photos offers three immediate download choices for accepted contacts: unmetered networks, any network, or only after a tap. The common core still requires explicit requests for strangers. Unknown settings remain disabled until a successful read/retry; pending saves reject repeated changes and ID replacement cancels the old presentation. Photos also offers original retention, an exact numeric MiB cache limit, measured byte usage, refresh and cache clear. Turning retention off remembers the saved limit. Changes that may erase originals require confirmation; Cancel changes nothing. History and saved sticker packs remain separate. Invalid input keeps the draft editable; unconfirmed storage results disable changes until refresh succeeds.

The Android app requires Android 12 or later. There is no Google developer account or Play Store listing. Users download the release APK directly from [GitHub Releases](https://github.com/abbat/dyapp/releases) and choose whether to install it on their own device. The first app version is still a minimal client; see [platform status](../architecture/overview.md).

The tagged release workflow builds an unsigned APK without secrets, then signs it in a separate GitHub Actions job using the `android-release` environment. It verifies the APK signature, includes the signed `dyapp-X.Y.Z-android.apk` in `SHA256SUMS` and the release provenance attestation, and publishes it only if signing succeeds. Manual workflow runs build but do not publish or sign.

Before publication, the release job checks the adaptive launcher icon in the signed APK,
installs the APK on a clean Android emulator, checks the installed version, and waits for
the first-run app-lock screen to appear after the Rust core responds. The install job uses the
signed artifact and has no access to the signing key.

In the employer filter, add and remove companies individually. To add several names,
paste one per line and choose **Add**. Semicolons remain part of a name. For an old
semicolon-separated list, choose **Import semicolon list**. The filter hides results
on your device.

## Private contact notes

Other people's profile pages include a **Private note** editor, even when public profile loading
fails. It reads and writes only the
active ID's private storage and own-device sync, including for blocked contacts. Notes do not
appear in public profiles, search, likes or chat messages. Loading failure keeps editing disabled
until Retry succeeds; it is not treated as an empty note. Saving waits for native readback. A failed
save retains the exact draft for retry; **Clear private note** clears the saved text only after a
successful native operation. Changing ID or profile opening discards that private draft and
its old presentation continuations. Text validation remains in the common core.

## Release hardening

The offline unsigned Release runner first checks the already-built APK with the same ELF profile
and SDK ZIP-alignment command before exporting packages; failure stops the unsigned producer too.
This early check needs no signing key and does not replace verification of the final signed bytes.
After signing, the release job runs
`python3 -B tools/scripts/check-hardening.py --android-apk SIGNED.apk`.
Both `arm64-v8a` and `x86_64` must contain the core. Every packaged JNI library,
including dependencies, must be a 64-bit shared ELF of the matching architecture,
with a non-executable stack, full RELRO, no RPATH/RUNPATH or text relocations,
a `__stack_chk_fail` canary import, no writable executable load, and evidence of a checked libc
call whenever its verified imports include a Bionic FORTIFY-covered function. If no covered
function is imported, the fortified-call requirement is inapplicable; this does not waive
canaries or any other ELF check. Known checked entries include the `_chk2` and `__open*_2`
variants. The inventory follows Bionic's [FORTIFY headers](https://github.com/aosp-mirror/platform_bionic/tree/731631f300090436d7f5df80d50b6275c8c60a93/libc/include/bits/fortify)
and [export map](https://github.com/aosp-mirror/platform_bionic/blob/731631f300090436d7f5df80d50b6275c8c60a93/libc/libc.map.txt);
update it when adopting new covered libc APIs. The pinned JNA native rebuild uses
`-D_FORTIFY_SOURCE=2` with `-O2` and `-fstack-protector-strong`; its repackaging step applies
this same ELF policy before an AAR can reach the application. Every load segment must have at least
16 KiB alignment and matching file/virtual page offsets. These imports do not prove that every Rust
or C function is protected. The shared unsigned release environment also enables
strong stack protection and fortify for the core's bundled C/C++ dependencies;
prebuilt third-party libraries retain their independent build provenance. Android import checks
read undefined callable dynamic symbols and cross-check their symbol/string section addresses,
sizes and offsets against the loader metadata and file-backed load segments. Missing or malformed
inventories fail closed; exported names, unused strings and data imports are not evidence of calls.
The symbol count must also agree with the loader's SYSV/GNU hash inventory; missing, conflicting
or incomplete chain coverage cannot hide imports behind a shortened section.

The same job runs `zipalign -c -P 16 4 SIGNED.apk` from the selected signing
Build-Tools directory, checking packaging alignment independently of ELF alignment.
Failures prevent artifact publication; rebuild the offending library or fix
packaging before signing again. See the [Android compatibility guidance](https://developer.android.com/guide/practices/page-sizes).
These checks do not establish runtime compatibility; device execution remains
required, and a newer NDK alone does not validate third-party prebuilt libraries.

## Signing key setup for the release maintainer

Before the first release, create one long-lived PKCS#12 signing key outside CI with alias `dyapp` and validity of at least 25 years. Make independent offline backups of both the keystore and its password, and test that a backup can sign and verify a disposable APK. Losing this key prevents normal updates of existing installations. Do not commit the key or put it in an issue or log.

Create a protected GitHub Actions environment named `android-release`, restricted to release tags and trusted maintainers. Add its two secrets:

| Secret | Value |
|---|---|
| `ANDROID_RELEASE_KEYSTORE_B64` | Base64 of the complete PKCS#12 keystore file, without line breaks |
| `ANDROID_RELEASE_PASSWORD` | The keystore and key password (the same password for both) |

Set the public repository variable `ANDROID_RELEASE_CERT_SHA256` to the signing
certificate fingerprint: exactly 64 lower-case hexadecimal characters from
`apksigner verify --print-certs` on a trusted APK signed with that key. The feed
publisher requires this independent pin, verifies application ID and version,
and compares the preceding attested APK before advertising an upgrade. A
missing pin, certificate change or non-increasing `versionCode` blocks feed
publication; no private signing key is passed to this verification step.

The signing job needs both secrets. It fails if either is missing, if the keystore cannot sign, or if `apksigner verify` fails. The key is never stored in the repository or passed to the unsigned build job. Keep the offline backup even after the GitHub secrets are set. Before publishing the first tag, verify the environment protection and the key's certificate fingerprint; use the same signing key for every later APK update.

## Message notices

Settings stores message-notice preferences separately for each ID: off, fixed **New message**,
the sender's short ID, or the ID and message text. Turning notices off keeps the content choice.
The switch and content choices wait for each save to complete before accepting another change.
A failed save restores the controls and shows an error. Replacing the ID or leaving the card
cancels its presentation continuation, including any permission request following an old save;
native persistence and message-content policy remain in the shared core.

## Local network permission

On Android 17 or later, the app requests local-network access once after unlocking the interface.
This permission also covers LAN connections made by the Rust core. Denying it leaves public Internet
access available, but LAN nodes can remain unreachable. A manual network check can request access
again; system permission settings remain available after denial. Background jobs never display the
permission dialog. Android 12–16 do not receive this request. A manual check rechecks the
permission each time. Closing the network form discards its pending request continuation so a
later permission result cannot act on another ID.

## Background mail

The app schedules a network-constrained background mail job for the active ready ID, requesting
a 15-minute period. Each run retries due queued messages and receives mail through the shared core.
A failed pass asks JobScheduler for a backoff retry instead of waiting for the next periodic run.
This is not an exact delivery interval or a push wake-up service. The app lock protects the interface;
it does not prevent this background receive. Missing or recovery IDs are skipped. The job is
configured as persisted; delivery across reboot or app update still requires v0.0.1 verification.
Doze/App Standby can defer jobs and network access until the platform permits them again; this
policy's device verification is planned after v0.0.1. Foreground use remains available for catch-up.

The same job can show a separate **Updates** notification for a newer release already verified
and cached by the shared core. It does so only while the app is in the background and Android
permits that channel. Tapping the notification opens the official release information page in
the browser after the app validates the address. Installation remains a separate action.
Notification failures do not fail the mail pass. Live feed checking is not yet activated.
Without a verified cached offer, this step stays quiet.
When a supported newer release is available, update settings show whether Android permits update
notifications. **Manage update notifications** requests permission or opens the relevant Android
settings. This does not enable message notifications or dismiss the in-app update notice.

## Share a profile

On a loaded profile page, **Share profile…** offers existing open chats, excluding the profile owner. Choosing a chat sends a profile link; it never creates a message request. The dialog distinguishes a sent link from one saved locally pending network delivery. After success, **Message** opens the destination chat. Cancel before choosing a chat sends nothing. Reopening starts a new choice; actions or completions retained from a cancelled or closed page cannot send or change the new dialog. An exact profile link in a live message appears as a profile button. Press it to load the verified profile; no linked profile is fetched before that press. If unavailable, the profile page offers retry. Back returns to the original chat.

## Check contact safety

Open a contact’s profile and choose **Safety check**. Compare the full number using a trusted
channel or choose a PNG or JPEG with the system image picker. Image selection accepts up to
2 MiB and 16 million source pixels. If the code does not match, check the selected IDs on both
devices. Compare the result and explicitly choose **Mark verified**.
The profile, chat and chat list show a verified mark or a pending device change. A device change
clears the mark. Acknowledge it and compare again before marking the contact verified.

Copying asks for confirmation. Android 13 and later hide the sensitive content in the clipboard
preview. The app attempts to clear that same copy after one minute when it can access the clipboard.

## Install

Download the signed APK and `SHA256SUMS` from the same
[GitHub release](https://github.com/abbat/dyapp/releases/tag/v0.0.1). Run these commands
in the download folder. They require a single matching entry in `SHA256SUMS`, check the
APK's bytes against it and verify its provenance against the release workflow and tag.

```sh
apk=dyapp-0.0.1-android.apk
awk -v file="$apk" '$2 == file { print; count++ } END { exit (count != 1) }' SHA256SUMS > "$apk.sha256" &&
    shasum -a 256 -c "$apk.sha256" &&
    gh attestation verify "$apk" --repo abbat/dyapp \
        --signer-workflow abbat/dyapp/.github/workflows/release.yml \
        --source-ref refs/tags/v0.0.1
```

Once both checks pass, open the APK on your phone. Android may ask you to allow installation from the
browser or file manager. On devices subject to
[Android developer verification](https://developer.android.com/developer-verification/guides/faq),
an unregistered APK may also require the one-time advanced install flow. ADB installation remains
available. Requirements can change by region and Android version, so check the current policy
before distributing a release. Future updates must be signed with the same key.

Download the SPDX inventory of the Rust core and Gradle release dependencies for the same tag.
To check its checksum, use `dyapp-0.0.1-android.spdx.json` in place of the APK filename in
the `SHA256SUMS` check above.

```bash
gh release download v0.0.1 --repo abbat/dyapp --pattern 'dyapp-0.0.1-android.spdx.json'
gh attestation verify dyapp-0.0.1-android.spdx.json --repo abbat/dyapp \
    --signer-workflow abbat/dyapp/.github/workflows/release.yml \
    --source-ref refs/tags/v0.0.1
```
