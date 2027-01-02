# iOS client

**Settings → Privacy → [Your privacy in dyapp](privacy.md)** opens the guide in your browser.

In **Settings → Privacy**, select **Matches** or **Nobody** under **Show recent activity to**.
The unlocked app can announce when it comes to the foreground or opens a connected ID.
Choosing Nobody stops new signals. Peers can still see an existing mark for up to two hours.
Received activity stays visible in the chat list and open conversation.
Settings also stores the typing indicator preference for this ID. Sending typing indicators
requires a direct client connection and is deferred. After an unconfirmed save, read the setting
again before changing it.

The `DYApp` client for iOS runs on iOS 15 or later. Older or unknown OS versions stop before native
and network initialization; every release reviews this offline baseline. It covers IDs, the network
connection, the public profile, search, the Chats lists and the chat screen with message sending.
On opening an ID with an active network, the app resumes proof or publication when the
saved confirmation still applies. The editor shows the accepted version and signed public fields
while preserving edits. Cancelling proof or cancelling the pending publication discards the saved
confirmation before dispatch.
**Settings** shows the installed app version. Under **Appearance**, choose **Follow the system**,
**Light**, or **Dark**. The app remembers your choice after restart, and it applies to the lock screen.
**Language** opens DYApp’s page in iOS Settings. DYApp declares English and Russian localizations,
so iOS offers a per-app language choice on that page. Select the language there and reopen DYApp.
iOS controls the preferred language and its fallback.
Settings opens six categories: **Appearance**, **Privacy**, **Notifications**, **Photos**,
**Account** and **About**. In Account, **IDs on this device** and **Devices** show counts
and open searchable lists. Create, select or remove an ID in its list. If the checks before
removal fail, the ID stays on the device. Tap **Retry** to check again. Open **Devices**
to refresh the list or disconnect a device. Tap **Close** in either list to return to Account.
Network and link setup also open from Account.
Blocked and passed profiles open from Privacy. Manage sticker packs in the chat picker.

**Forget shared packs** in the chat revokes this contact’s permission to request previously
shared packs from this device. Saved packs, messages and replies already accepted by a node remain.
Check the full Pack ID before confirming removal. Chat history and copies on other devices stay.
If the picker cannot load its sticker page or saved packs, use **Retry** next to that list.
A failed received pack shows the reason in the chat. If the saved-pack storage is full,
open the sticker picker to remove a saved pack and make room.
**Report a problem** under **About** opens the GitHub issue form in your browser.
**Diagnostics** under **About** shows received and sent payload bytes for this
app process and the current message-store size. **Refresh** updates the measurements.

In **Settings → Photos**, choose when to download originals from accepted contacts. All three
options are listed on the screen. The checkmark shows the saved setting.

In an active ID's settings, **Media cache** shows the local usage and the saved budget
(1–10,240 MiB). You can change whether originals are kept, adjust the budget, or clear cached
originals after confirmation. Clearing the cache preserves chat history and saved sticker packs.
If a change fails, refresh the cache state before making another change.

In **Settings → Privacy → Viewed you**, tap anywhere on a row to open that person's profile.

**Chats** on the Ready screen lists Liked you, message requests and conversations of the current
ID. Counts come from local data, and the app checks the mailbox once a minute while it runs.
A row opens its chat; **Chats** at the top of the chat goes back. A first message waits for a reply
before you can write more. Text that could not go out yet stays queued and is not sent twice. The
**...** button beside your own message edits it, or deletes it for both sides after a confirmation.
Messages with web links show the destination hosts below the text, including both spellings for internationalized hosts.
The menu at the top right of a chat names the person on this device, compares the safety number, clears
this device's copy, mutes notifications and blocks the person. **Compare safety number** shows the 60
digits and the pair's QR code for comparison with that person. A name you gave shows on the chat and its row; without one, the
person's public name shows with its mark and the short Peer ID. A request has its **Block** under the notice. After a block, Chats says whether the node has
revoked that person's access yet. Message reactions and their picker are planned; this build does
not show reaction controls.

A Liked you row, a search result and the name at the top of a chat open that person's page. **Like**
sends a like and a mutual like shows a match; **Message** opens the chat. **Share** sends the page to
one of your open chats, where it shows as a profile button that opens the page. **Liked** takes the like back
after a confirmation. **Pass** hides the person from Liked you and can be undone on the page, and
**Block** asks first and closes the page.

**Search** on the Ready screen asks the search nodes of the active network for a sample of
published profiles. A sample is not a complete list, and the app lists only profiles whose signature
and filters it verified. After the first sample, filters appear for the fields the nodes offer: age,
height, country and place, **Only people looking for someone like me** (it needs your gender and a
birth date that gives your exact age in the saved profile) and more values. Each result shows the end
of the Peer ID, the possible age and the country. Opening a result shows its full Peer ID and public
fields with the same actions, and **Back to results** returns to the same sample without a new query. When some nodes fail,
the matches found stay and each node problem is listed. You can try the search again even if an
incomplete sample returned no verified matches. **Load more results** appends the next
page to the current search. **Search** starts a new query with the selected filters.

After creating or reopening an ID without an active network, the connection form opens
automatically. An ID with an active network reaches Ready; **Network connection** opens
the form again. If the active file cannot be read, the app shows an error with Retry and keeps
the ID intact. The form accepts bootstrap nodes
(one address per line) and an optional network name. **Save draft** keeps edits for this
ID across restarts without changing the active connection.
**Check connection** saves the draft and shows an outcome beside each address; it does not
activate the network until you tap **Continue** after a compatible result. Cancel stops a running
check; Retry reuses the draft. Continue opens the profile editor after activation succeeds.

The public profile draft editor has optional pickers; **Not published** leaves each one
unset. Name, height, about, who you are looking for (genders and partner age) and the **Not
looking now** switch are optional too, as are birth year, month and day. **Save draft** checks any
supplied combination with the shared profile rules and stores it in this ID's `client.db`; an invalid
value shows what to fix and leaves the prior draft unchanged. **Preview public profile** reads the saved draft, shows
only selected public values, the exact birth parts and possible age, and warns that others may
keep copies after deletion. A full date has an additional warning.
The editor also shows separate 18+ and public-data confirmations and the eligibility result for
the saved draft. Changing or saving any field clears both confirmations. They are never needed to
save or preview. Unsaved edits disable confirmation until saved. After both confirmations and the
eligibility check, **Publish profile** runs the shared proof in short saved steps, then publishes
through the active network. **Cancel preparation** keeps the draft and progress. On success the
screen shows the verified version and exact public fields; after failure, repeat both confirmations
and retry. If the app cannot confirm cancellation of a pending publication, it warns that sending
may already have started. After a publication, **Hide from search** takes the profile out of search and keeps the
draft; publishing again shows it. Anyone with your Peer ID can still open it, and fetched copies remain.

Another person's profile has a private save/remove action, independent of Like. It reads and writes
this ID's favorites through the shared native session and stages synchronization only for its
own devices; saving sends no Like or message to that person. An unreadable saved flag offers Retry
without guessing its value, and a failed change keeps the last confirmed state. Search also offers
a collapsible saved-profile list. Expanding or refreshing reads local IDs only; a row opens the
public profile only after an explicit tap. Remove works without fetching that profile. Failed list
reads remain errors rather than empty collections, and a failed removal keeps the last rows.
The same page provides a clearly private multiline note, separate from public fields and Like.
Save preserves exact valid text through the common note API; Clear explicitly saves an empty note.
A failed read disables editing and offers Retry. Failed save/clear keeps the draft for correction or
retry. Leaving the page or changing ID retires its private draft and old responses; admitted
native writes still finish. Notes never enter the public profile, search result or peer message.
Native runtime and rendered acceptance remain required.

The chat list shows a bounded preview of the newest item, including photos and stickers, using
the shared core projection. A text message's menu offers **Forward**. Choose another chat from the list supplied by the
core. If delivery is queued, the app retains that submission and shows its queued status.

**Account** lists the device's IDs, marks the current one, and opens its network form.
Once the network is set up, open **Notifications** in Settings. When iOS lets the closed app receive, new
messages and likes admitted by the common native mail pass post one replacing notice, and a tap opens the app behind its
lock. iOS decides when that happens, at the earliest every 15 minutes and not while Background App
Refresh is off, so a notice can come late. The section turns it off for this ID or adds the
sender's name and the message, which show only while Show Previews in iOS Settings is not Always, and
says when iOS blocks notices, with **Allow** to ask or to open iOS Settings. **Privacy** holds
**Send read receipts** and the **Blocked people** and
**Passed people** lists: each row undoes the block or the pass, and a blocked row can retry a
pending token revocation. ID, device, blocked/passed and saved-profile lists search complete
local IDs and cached names, show at most 32 rows per page and offer Refresh. A failed read preserves
known rows.
**Updates** shows the check interval, the last check and that updates for this platform are not
published yet; its controls stay disabled and it sends no request.
**Create another ID** makes a separate Peer ID only after you tap it. **Switch to this
ID** reopens an existing key before selecting it; an unreadable ID stays unavailable.
A failed Create or Switch shows an error and keeps your current selection. For a selected UUID
ID, **Remove this ID** shows its Peer ID and whether another local entry holds the same
key. If this is the last local copy, the confirmation explains the need for a backup. **Keep ID**
cancels. **Remove permanently** erases that local copy and its chats, matches and likes from this
device, then returns to setup or the ID picker.
A published profile is withdrawn from search first; if no node takes the withdrawal, Settings shows
an inline warning with **Retry**, **Keep ID** and **Remove anyway**. Only the last action
removes the key without a confirmed withdrawal. The profile can remain searchable until nodes
expire it, and another device can keep it published. The warning stays until you choose an action.
Legacy IDs cannot be removed here. In the picker, select a surviving Peer ID or create
another ID explicitly; an unreadable or deleting entry cannot be selected.

The birth year, month and day fields keep their labels visible after you enter a value.
Add public interests individually or paste a list with one interest per line. The shared core
validates and normalizes the entire addition at once. Remove items individually and save the draft.
Search offers an interest filter when the network supports it.

ID settings show the originals cache usage and allow you to change retention or its exact
MiB limit. Clearing cached originals requires confirmation and leaves chat history and saved
sticker packs intact. If the result of a change is uncertain, refresh the cache state before
making another change.

When you reopen a profile, iOS retries a confirmed publication if the saved draft and visibility
still match. Before dispatch, select **Cancel publication** in the profile editor to keep the draft
and cancel the saved publication.

In **Compare safety number**, confirm **Copy safety number** to copy the grouped digits. The
clipboard entry stays on this device and expires after 60 seconds. On iOS 17 and later, you can
also scan the contact’s QR code with a supported camera or select a photo of it. A matching code leaves verification status unchanged.
On the other person's profile, **Mark verified** confirms the currently published profile after your
comparison; **Remove verified mark** removes only that local trust mark. The mark is visible in the
chat list and the open chat. A changed device produces a separate notice in the chat; acknowledging
it does not restore the verified mark.

In the employer filter, add and remove companies individually. To add several names,
paste one per line and choose **Add**. Semicolons remain part of a name. For an old
semicolon-separated list, choose **Import semicolon list**. The filter hides results
on your device.

## Linked devices

In **Settings → Account → Devices**, refresh the list to check the published profile.
Confirm before disconnecting another device. Approving a full-access link, disconnecting a device
and removing an ID require fresh iOS device-owner authentication immediately before the operation.
Cancelling or refusing it changes nothing. Withdrawal Retry and **Remove anyway** each prompt again.
You can start receiving a profile during first launch
or from **Settings → Account**. Once the network is active, create a link code and show its QR or copy the text to the device that already owns the profile. On that device, enter the code, choose its QR image, or scan it with the camera on a supported iPhone running iOS 16 or later, then confirm full control. Return to the receiving device and refresh the invitation to check for the transfer.

If mailbox access fails on a disconnected device, the app verifies the revocation against the
published profile before removing that device's local copy of the ID. An unavailable
network leaves the local copy in place until the app can verify the revocation.

## Download and verify the IPA

CI builds `dyapp-<version>-arm64-ios-unsigned.ipa` on `macos-15`. The project has no Apple
Developer Program account, so the release IPA is unsigned. iOS requires a signature for
installation. To run the app on an iPhone, build it from the release tag and sign it in Xcode
using the instructions below.

Download the IPA and `SHA256SUMS` together from
[v0.0.1](https://github.com/abbat/dyapp/releases/tag/v0.0.1). Run these commands
in the download folder. Compare the digest from the first command with the IPA entry in
`SHA256SUMS`. The second command checks the attestation against the release workflow and the v0.0.1 tag.

```sh
ipa=dyapp-0.0.1-arm64-ios-unsigned.ipa
shasum -a 256 "$ipa"
gh attestation verify "$ipa" --repo abbat/dyapp \
    --signer-workflow abbat/dyapp/.github/workflows/release.yml \
    --source-ref refs/tags/v0.0.1
```

Release CI checks the packaged IPA for the declared DYApp app icon and its bundled resources.

The unsigned IPA must contain a thin arm64 Mach-O executable with `MH_PIE` set and
`MH_ALLOW_STACK_EXECUTION` clear. These header checks catch changes that disable
address randomization or allow stack execution, and require only Python's standard
library. The verifier allows embedded-framework search paths and does not infer
stack canary or fortify coverage from individual C imports.

Download the SPDX inventory of the IPA's Rust dependencies for the same tag and verify its provenance.
Run `shasum -a 256 dyapp-0.0.1-ios.spdx.json` after downloading it and compare
the digest with the entry for that filename in `SHA256SUMS`.

```bash
gh release download v0.0.1 --repo abbat/dyapp --pattern 'dyapp-0.0.1-ios.spdx.json'
gh attestation verify dyapp-0.0.1-ios.spdx.json --repo abbat/dyapp \
    --signer-workflow abbat/dyapp/.github/workflows/release.yml \
    --source-ref refs/tags/v0.0.1
```

## Build from source

You need a Mac with Xcode 16, Rust 1.99 (`rustup`) and [XcodeGen](https://github.com/yonaskolb/XcodeGen)
2.46. Check out the released tag, then build the Rust core and generate the Xcode project:

```sh
git clone --branch v0.0.1 https://github.com/abbat/dyapp.git && cd dyapp
rustup target add aarch64-apple-ios
bash tools/scripts/build-apple-core.sh ios-device release
xcodegen generate --spec clients/ios/project.yml --project clients/ios
```

## Install on your own iPhone

The simplest path is Xcode: open `clients/ios/DYApp.xcodeproj`, select the `DYApp` target, and in
"Signing & Capabilities":

- turn on "Automatically manage signing" and pick your team. A free Apple ID works too; its
  profile expires after 7 days;
- set a bundle identifier of your own, for example `com.<you>.dyapp`.

The project sets `CODE_SIGNING_ALLOWED = NO` so CI builds without an account: under "Build
Settings", set it to `Yes` for the `DYApp` target. Connect the iPhone, enable Developer Mode on it
(Settings → Privacy & Security), choose it as the run destination and press Run.

## Sign for several devices

A paid Apple Developer Program member can archive the app and export it for devices registered
to their team. Replace the example team ID and bundle identifier with your own before running
these commands. See [Apple's development-device distribution guide](https://developer.apple.com/documentation/xcode/distributing-apps-to-your-development-devices).

```sh
team_id=ABCDE12345
bundle_id=com.example.dyapp
xcodebuild -project clients/ios/DYApp.xcodeproj -scheme DYApp -configuration Release \
    -destination generic/platform=iOS -archivePath build/DYApp.xcarchive \
    -allowProvisioningUpdates CODE_SIGNING_ALLOWED=YES CODE_SIGN_STYLE=Automatic \
    DEVELOPMENT_TEAM="$team_id" PRODUCT_BUNDLE_IDENTIFIER="$bundle_id" archive
plutil -create xml1 build/ExportOptions.plist
plutil -insert method -string release-testing build/ExportOptions.plist
plutil -insert teamID -string "$team_id" build/ExportOptions.plist
xcodebuild -exportArchive -archivePath build/DYApp.xcarchive -exportPath build/export \
    -exportOptionsPlist build/ExportOptions.plist -allowProvisioningUpdates
```

Install `build/export/DYApp.ipa` on each registered device using
[Apple Configurator](https://support.apple.com/guide/apple-configurator-mac/cad4cd08c03/mac).
Check that the app starts and closes on each device.
