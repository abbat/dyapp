# Windows desktop client

**Settings → Privacy → [Your privacy in dyapp](privacy.md)** opens the guide in your browser.

In **Settings → About**, **Report a problem** opens the GitHub issue form in your browser.

When you reopen an ID, the app continues proof or publication from its saved confirmation.
If the network is unavailable, the app retries during sync.
Use **Cancel pending publication** in the profile editor while the request can still be cancelled.

The `dyapp` client for Windows is a portable ZIP with one EXE and no installer. This first version
uses the shared desktop interface for IDs, profiles, search and chats.

In an open ID, **Settings** lists local IDs. If the list cannot be read, use **Refresh
list** before removing an ID. **Add a new ID** opens the
key-storage choice, and **Switch or add an ID** opens the ID picker. Creating an
ID still requires an explicit storage choice and shows the file-key backup warning.
**Remove this ID** opens the confirmation screen and warns that local chats, matches and likes
for that ID will be deleted. Before removing the last local file key, it tells you how to back
up the ID folder. If publication status cannot be checked, close the dialog and try again.
**Cancel** returns to Settings.
Settings also displays the current ID's bootstrap-address editor and connection status;
Back returns the same editor to Ready with its edits intact.

## Optional node

Settings → Node can enable the store/search node while the app is open and set its disk and
connection limits. It is off by default. The node belongs to this installation: switching,
adding or removing IDs leaves it running. Saving enabled node settings or explicitly
activating a network applies that network to the node. Relaunch restores its saved configuration;
Quit stops it. Its `node.json` settings and `node/` data sit outside ID folders.

The shared Privacy interface includes [received profile views](linux.md#received-profile-views),
with local search/pages and explicit profile opening.

## Share a profile

On a profile page, **Share** offers existing open chats, excluding the profile owner.
A failed send keeps the picker open for retry. The recipient sees a profile card;
opening it fetches the verified profile, where **Message** opens a chat.
Unavailable or locally blocked profiles show an error. Blocked profiles are checked
before the network request and again before displaying its result. If the active
network changes while the profile loads, retry the card on the new network.
A search still running on the previous network also fails without showing its results;
run it again on the active network.

## Save a profile privately

On a loaded profile page, **Save privately** adds it to this ID's saved state;
**Remove from saved** reverses it. This sends no like or notification to its owner.
Your own devices share the change. If saved status cannot be read, retry that read
before changing anything. **Search → Saved profiles** lists saved peers from this
device in pages of up to 32. Search by full Peer ID or private local name.
**Refresh saved profiles** retries loading and keeps the previous page on a read error.
A row fetches the verified
profile only when opened. An unavailable or deleted profile can still be removed.
Blocked peers are hidden from this list.

## Private contact notes

On a loaded profile, **Private note** is separate from the public profile. Enter up
to 2000 characters; case and line breaks are kept. **Save note** stores the change
for this ID and shares it only with your own devices when connected. The
person receives no note, like or notification. **Clear saved note** reverses a saved
note. Failed writes keep your text for retry; failed reads require **Retry loading
note** before editing. Save before leaving the profile: unsaved edits are discarded
on Back or ID change.

## Sticker packs

In Settings → Stickers → Saved packs, choose **Import TAR…** to save a local pack
(up to 8 MiB). Importing sends nothing. Refresh restarts the list; Next page shows
more packs. The 300 MiB limit never removes a saved pack automatically. Import/read errors keep
existing packs; open Details and retry. **Remove…** next to a pack asks for confirmation;
Cancel or Escape changes nothing. Removal affects only this saved copy and also works for
unreadable packs. After an uncertain error, refresh before retrying. Sending remains planned.

Sticker history is prepared to show emoji and pack name without downloading media.
Image display, chat delivery and Add pack remain planned.

## Interests

In **Interests**, add or remove individual tags (up to 32 tags, 64 characters each).
Press Enter or select **Add interest** to add the typed tag. Paste multiple tags one per line.
Saving shows their canonical lowercase spelling; clearing all lines removes them.
Interests appear in the public preview and profile page. When the connected search
providers support it, **Interest** filters by one tag, ignoring case and surrounding
spaces; leave it empty for no interest filter.

In the employer filter, add and remove companies individually. To add several names,
paste one per line and choose **Add**. Semicolons remain part of a name. For an old
semicolon-separated list, choose **Import semicolon list**. The filter hides results
on your device.

## Build

The scheduled `release-sizes` workflow builds the release EXE on `windows-2022`, packs it with
`tools/scripts/package-windows-zip.py` into `dyapp-<version>-x86_64-windows.zip` (`dyapp.exe` and
`LICENSE` in one folder), extracts that ZIP and opens and closes the window. Before packing,
`tools/scripts/check-hardening.py` checks that the EXE is a 64-bit image with ASLR, high-entropy
ASLR and DEP, and keeps its relocations; Control Flow Guard is off, as Rust leaves it. The ZIP is the run's
`windows-zip` artifact.

## Download

A tagged release builds the same ZIP and publishes it on the
[release page](https://github.com/abbat/dyapp/releases/tag/v0.0.1) with `SHA256SUMS` and build
provenance. Once v0.0.1 is published, download the ZIP and `SHA256SUMS` into one folder.
In PowerShell, verify both the checksum and the attestation before extracting the ZIP.

```powershell
$zip = 'dyapp-0.0.1-x86_64-windows.zip'
$entry = @(Get-Content SHA256SUMS | Where-Object { $_ -match "^[0-9a-f]{64}  $([regex]::Escape($zip))$" })
if ($entry.Count -ne 1) { throw 'Expected exactly one checksum for the ZIP' }
if ((Get-FileHash $zip -Algorithm SHA256).Hash -ne $entry[0].Substring(0, 64)) {
    throw 'The ZIP checksum does not match'
}
gh attestation verify $zip --repo abbat/dyapp `
    --signer-workflow abbat/dyapp/.github/workflows/release.yml `
    --source-ref refs/tags/v0.0.1
```

Download the Windows Cargo dependency SBOM for the same tag and verify its provenance.
To check its checksum, substitute `dyapp-0.0.1-windows.spdx.json` for the ZIP filename in
the PowerShell commands above.

```powershell
gh release download v0.0.1 --repo abbat/dyapp --pattern 'dyapp-0.0.1-windows.spdx.json'
gh attestation verify dyapp-0.0.1-windows.spdx.json --repo abbat/dyapp `
    --signer-workflow abbat/dyapp/.github/workflows/release.yml `
    --source-ref refs/tags/v0.0.1
```

Continue only if the checksum check completes without error and `gh attestation verify`
succeeds. The attestation check requires the [GitHub CLI](https://cli.github.com/).

## Run

1. Check the ZIP as in [Download](#download).
2. Extract it anywhere, for example to `%LOCALAPPDATA%\Programs\`.
3. Run `dyapp.exe`.

The window uses the Microsoft Edge WebView2 Runtime. Windows 11 ships it, and Windows 10 gets it
with updates. If the window does not open and WebView2 is missing (it is not in "Apps"), install
the Evergreen Runtime from Microsoft's
[WebView2 page](https://developer.microsoft.com/microsoft-edge/webview2/).

The EXE is not code-signed because no SignPath certificate is available for this release, so
SmartScreen may say "Windows protected your PC" on the first run. Choose "More info", then "Run
anyway", only for a ZIP whose checksum matched and whose build provenance was verified with
`gh attestation verify` as in [Download](#download). No Authenticode signing is provided in v0.0.1.

## Notifications

While the app runs, also with the window hidden, new messages and likes from people you did not
mute post one toast unless the window has focus. A new one replaces the last, and a click on it
shows the window. By default it says only "New message"; Settings can turn it off or add the name,
or the name and the message, per ID. Windows settings decide whether toasts show and whether
they appear on the lock screen. So that Windows shows toasts from a folder app, each launch writes
the sender name under `HKCU\Software\Classes\AppUserModelId\com.dyapp`.

## Remove

Delete the extracted folder. WebView2 keeps its cache under `%LOCALAPPDATA%\com.dyapp`; delete
that folder too, and the `HKCU\Software\Classes\AppUserModelId\com.dyapp` registry key, to
remove everything.
