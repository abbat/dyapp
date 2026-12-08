# macOS client

Who can see what about you: [Your privacy in dyapp](privacy.md).

When you reopen an identity, the app continues proof or publication from its saved confirmation.
If the network is unavailable, the app retries during sync.
Use **Cancel pending publication** in the profile editor while the request can still be cancelled.

The shared Privacy interface includes [received profile views](linux.md#received-profile-views),
with local search/pages and explicit profile opening.

The `DYApp` client for macOS is a universal app (Apple silicon and Intel) for macOS 12 or later.
It covers identities, the network connection, the public profile, search, the Chats lists and the
chat screen with message sending.

**Chats** on the Ready screen lists Liked you, message requests and conversations of the current
identity. Counts come from local data, and the app checks the mailbox once a minute while it runs.
A row opens its chat; **Chats** at the top of the chat goes back. A first message waits for a reply
before you can write more. Text that could not go out yet stays queued and is not sent twice. The
**...** button beside your own message edits it, or deletes it for both sides after a confirmation.
The menu at the top right of a chat names the person on this device, compares the safety number, clears
this device's copy, mutes notifications and blocks the person. **Compare safety number** shows the 60
digits and the QR code of the pair to check with that person; this app does not scan a code or record
a match yet. A name you gave shows on the chat and its row; without one, the
person's public name shows with its mark and the short Peer ID. A request has its **Block** under the notice. After a block, Chats says whether the node has
revoked that person's access yet.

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
the matches found stay and each node problem is listed.

After creating or reopening an identity without an active network, the connection form opens
automatically. An identity with an active network reaches Ready; **Network connection** opens
the form again. If the active file cannot be read, the app shows an error with Retry and keeps
the identity intact. The form accepts bootstrap nodes
(one address per line) and an optional network name. **Save draft** keeps edits for this
identity across restarts without changing the active connection.
**Check connection** saves the draft and shows an outcome beside each address; it does not
activate the network until you click **Continue** after a compatible result. Cancel stops a running
check; Retry reuses the draft. Continue opens the profile editor after activation succeeds.

The public profile draft editor has optional pickers; **Not published** leaves each one
unset. Name, height, about, who you are looking for (genders and partner age) and the **Not
looking now** switch are optional too, as are birth year, month and day. **Save draft** checks any
supplied combination with the shared profile rules and stores it in this identity's `client.db`; an invalid
value shows what to fix and leaves the prior draft unchanged. **Preview public profile** reads the saved draft, shows
only selected public values, the exact birth parts and possible age, and warns that others may
keep copies after deletion. A full date has an additional warning.
The editor also shows separate 18+ and public-data confirmations and the eligibility result for
the saved draft. Changing or saving any field clears both confirmations. They are never needed to
save or preview. Unsaved edits disable confirmation until saved. After both confirmations and the
eligibility check, **Publish profile** runs the shared proof in short saved steps, then publishes
through the active network. **Cancel preparation** keeps the draft and progress. On success the
screen shows the verified version and exact public fields; after failure, repeat both confirmations
and retry. After a publication, **Hide from search** takes the profile out of search and keeps the
draft; publishing again shows it. Anyone with your Peer ID can still open it, and fetched copies remain.

The window reopens where you left it, at the same size, and moves back to a display if it would be
out of reach. Closing it only hides it: the app keeps running and a click on its Dock icon or **Open**
in the menu-bar icon brings the window back. **Quit** in that menu, the app menu or Cmd+Q ends the app.

A status bar under the window shows the data received and sent since the app started and the size
of this identity's messages, or says they are unavailable until the app connects or has messages.

**Settings** lists the device's identities, marks the current one, and opens its network form.
Its **Window** section has **Show icon in menu bar** (on by default) and **Close window to menu bar**
(off by default, needs the icon), which also takes the app out of the Dock while the window is hidden.
Its **Storage** section shows the identity folder, the size and path of this identity's messages
(**Unavailable** until the network is set up) and the free space on the disk, every 10 seconds.
Once the network is set up it also holds **Notifications**: while the app runs, also with the window
hidden, new messages and likes from people you did not mute post one notice unless the window has the
focus, and a click shows the window. The section turns it off for this identity or adds the sender's
name and the message, and says when macOS blocks notices, with **Allow** to ask or to open System
Settings. It then holds **Send read receipts** and the **Blocked people** and
**Passed people** lists: each row undoes the block or the pass, and a blocked row can retry a
pending token revocation.
**Updates** shows the check interval, the last check and that updates for this platform are not
published yet; its controls stay disabled and it sends no request.
**Create another identity** makes a separate Peer ID only after you click it. **Switch to this
identity** reopens an existing key before selecting it; an unreadable identity stays unavailable.
A failed Create or Switch shows an error and keeps your current selection. For a selected UUID
identity, **Remove this identity** shows its Peer ID and a backup warning; **Keep identity**
cancels. **Remove permanently** erases that local key and returns to setup or the identity picker.
A published profile is withdrawn from search first; if no node takes the withdrawal, choose **Retry**,
**Keep identity** or **Remove anyway**, and the profile then disappears from search within 30 days.
Legacy identities cannot be removed here. In the picker, select a surviving Peer ID or create
another identity explicitly; an unreadable or deleting entry cannot be selected.

This project has no Apple Developer ID. The published
`dyapp-<version>-universal-macos-unsigned.zip` contains an **ad-hoc signed** bundle without Developer ID or notarization. It is the exact
output of the native macOS CI build; the release waits for the unit and UI tests of the same tag.
A Mac does not open it as downloaded. An Apple Developer Program member can build and sign
a copy from the same tag; that signed copy is theirs, not an upstream release.

## Where the ZIP comes from

The tagged `release` workflow builds Release on `macos-15` with `CODE_SIGNING_ALLOWED=NO` and checks
the bundle (`tools/scripts/package-apple-release.py`: both architectures, executable, layout).
`tools/scripts/check-hardening.py` then checks that each slice of the executable is a PIE with no
executable stack and no `LC_RPATH`, and that the bundled C code imports the stack protector;
`tests/scripts/check-macos-icon.py` checks that the ZIP's `CFBundleIconFile` is the app icon. The
hardened runtime is a signing flag, and this ad-hoc signature does not enable it. CI extracts the ZIP and verifies the bundle with
`codesign --verify --deep --strict`, then checks that modifying the extracted bundle breaks verification. The workflow then
publishes the ZIP on the [release page](https://github.com/abbat/dyapp/releases) with
`SHA256SUMS` and build provenance. No release has been published yet. Once v0.0.1 is available,
download the ZIP and `SHA256SUMS` from the same release. Run these commands in the download
folder. Compare the digest from the first command with the archive entry in `SHA256SUMS`.
The second command checks the attestation against the release workflow and the v0.0.1 tag.

```sh
archive=dyapp-0.0.1-universal-macos-unsigned.zip
shasum -a 256 "$archive"
gh attestation verify "$archive" --repo abbat/dyapp \
    --signer-workflow abbat/dyapp/.github/workflows/release.yml \
    --source-ref refs/tags/v0.0.1
```

CI has not tried the file on a fresh Mac.

Fetch and verify the macOS Cargo dependency SBOM for the same tag.

```bash
gh release download v0.0.1 --repo abbat/dyapp --pattern 'dyapp-0.0.1-macos.spdx.json'
gh attestation verify dyapp-0.0.1-macos.spdx.json --repo abbat/dyapp \
    --signer-workflow abbat/dyapp/.github/workflows/release.yml \
    --source-ref refs/tags/v0.0.1
```

## Build from source

You need a Mac with Xcode 16, Rust 1.99 (`rustup`). Check out the released tag, then build the shared Tauri client:

```sh
git clone --branch v0.0.1 https://github.com/abbat/dyapp.git && cd dyapp
rustup target add aarch64-apple-darwin x86_64-apple-darwin
python3 tools/scripts/build-macos-client.py --profile release --universal
```

The app is `build/macos/release/DYApp.app`. The project links the Rust core statically
and embeds no frameworks, so one signature covers the bundle.

## Run your own build

A local build carries no quarantine flag. To open it on the Mac that built it, sign it ad hoc:

```sh
codesign --force --sign - build/macos/release/DYApp.app
open build/macos/release/DYApp.app
```

The app in the CI ZIP already has an ad-hoc signature. Once the ZIP's SHA-256 matches the published
digest and its attestation verifies, extract it. Clear the quarantine flag with
`xattr -dr com.apple.quarantine DYApp.app` and launch it with `open DYApp.app`.

## Sign and notarize for other Macs

For other Macs, an Apple Developer Program member signs the app with their own Developer ID and has
Apple notarize it ([Apple: notarizing macOS software](https://developer.apple.com/documentation/security/notarizing-macos-software-before-distribution)):

```sh
app=build/macos/release/DYApp.app
codesign --force --options runtime --timestamp \
    --sign "Developer ID Application: <Name> (<TEAMID>)" "$app"
codesign --verify --strict --verbose=2 "$app"
ditto -c -k --keepParent "$app" DYApp.zip
xcrun notarytool store-credentials dyapp --apple-id "<id>" --team-id "<TEAMID>"  # once
xcrun notarytool submit DYApp.zip --keychain-profile dyapp --wait
xcrun stapler staple "$app"
spctl --assess --type execute --verbose "$app"  # accepted, source=Notarized Developer ID
ditto -c -k --keepParent "$app" DYApp-notarized.zip
```

Copy `DYApp-notarized.zip` to a Mac where the app has never been installed. Extract it and check
that the app opens and quits. Distribute this archive under your own name because it contains
your signature.
