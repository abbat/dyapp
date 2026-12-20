# Linux desktop client

**Settings → Privacy → [Your privacy in dyapp](privacy.md)** opens the guide in your browser.

In **Settings → About**, **Report a problem** opens the GitHub issue form in your browser.

When you reopen an ID, the app continues proof or publication from its saved confirmation.
If the network is unavailable, the app retries during sync.
Use **Cancel pending publication** in the profile editor while the request can still be cancelled.

The `dyapp` desktop client for Linux is a WebKitGTK window. It opens local IDs,
connects to bootstrap nodes, edits and publishes a public profile and searches published
profiles and opens chat histories.

## Received profile views

**Settings → Privacy → Viewed you** shows the latest locally received viewing day per person,
as a UTC date. Your own send-views setting does not hide received history. Search and page
controls use the shared local collection; refreshing a failed read preserves known rows.
**Open profile** fetches that person's verified profile; Back restores the list query/page.
Reading the list sends no view and makes no Like or match. Opening a profile can send an
optional view according to the privacy setting.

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

In an open chat, press the sticker icon beside the message field. Choose Recent or a saved
pack, then an image to send that sticker alone. The text draft stays in the composer. The
picker shows eight images per page; Previous/Next changes images and Previous packs/More packs
changes the pack choices. Cancel or Escape closes it. **Manage packs** opens the collection;
its Cancel returns to a refreshed picker. Choose **Import TAR…** under Saved packs to save a local pack
(up to 8 MiB). Importing sends nothing. Refresh restarts the list; Next page shows
more packs. The 300 MiB limit never removes a saved pack automatically. Import/read errors keep
existing packs; open Details and retry. **Remove…** next to a pack asks for confirmation;
Cancel or Escape changes nothing. Removal affects only this saved copy and also works for
unreadable packs. After an uncertain error, refresh before retrying. A queued sticker appears in
the thread with its delivery status; closing the picker does not recall a committed send.

Visible stickers load under the same automatic-download policy as chat photos. **Load sticker**
explicitly retries an image. When unavailable, the emoji and pack name stay readable; saved
packs can supply the image locally. Stickers have no bubble or caption. You can delete your own
sticker in an open chat; Edit and Forward are unavailable. **Add pack** under a received sticker
requests its pack from the sender. Offline requests stay queued. **Stop waiting** cancels local
acceptance, while an already sent request cannot be recalled. **Retry** keeps the current answer;
**Request fresh copy** asks again after a verification failure (the sender can answer once a day).
Quota or storage errors link to Manage packs. Uncertain actions refresh status before allowing
another choice; saved packs stay on this computer until you remove them. If notification content
is set to include message text, a new unread sticker shows its emoji and “Sticker”. The default
notification still hides sender and content; stickers do not trigger a media download for previews.

**Clear chat** names the contact and full Peer ID before confirmation. It removes this
computer's messages/originals and cancels pending pack requests. Saved packs and local recent
stickers stay. Already accepted mailbox packets cannot be recalled.

**Forget shared packs** in the chat revokes this contact’s permission to request previously
shared packs from this device. Saved packs, messages and replies already accepted by a node remain.

## Interests

In **Interests**, add or remove individual tags (up to 32 tags, 64 characters each).
Press Enter or select **Add interest** to add the typed tag. Paste multiple tags one per line.
Saving shows their canonical lowercase spelling; clearing all lines removes them.
Interests appear in the public preview and profile page. When the connected search
providers support it, **Interest** filters by one tag, ignoring case and surrounding
spaces; leave it empty for no interest filter.

## First launch

With no ID yet, the window explains what an ID is and offers the key storage: system
credential storage, preselected and recommended when the session has it (otherwise the reason is
shown and the app-data file is preselected), or an app-data file, which keeps the key unencrypted. The app cannot back up the key for
you. Nothing is created until **Create ID**. Restoring an existing ID is planned.

Step 2 shows the new full Peer ID with **Copy** and the Network form: check the bootstrap
addresses you were given and press **Check and connect**, or **Skip for now** and connect later in
**Settings → Network**.

If the active ID cannot be opened, the window says why in plain words. **Details**, collapsed,
holds the state code and the ID's folder and storage for a bug report, with **Copy**; below are
**Remove this ID…** (where removal is safe), **Switch or add an ID** and **Retry**.

A chat's **Name this contact** sets a private name for the active ID. It is shared with
that ID's linked devices when they synchronize, and is not shown to the contact. Leaving
the name empty removes it; Cancel changes nothing.

## Window layout

The selection menu follows the app language for **Copy** and **Copy Link with Highlight**.

The sidebar shows your avatar, saved profile name and active network above **Profile**, **Search**,
**Chats** and **Settings**. A profile with no saved name shows **Unnamed**. Below 1008 px the
sidebar shrinks to icons. Below 641 px it hides behind the **Menu** button in the top bar and
closes on Escape or a click outside it.

The app remembers the window size, position and maximized state when it exits and restores them on
the next launch. A window saved on a display that is gone opens centred on the primary display.
The window is at least 400×560 px. **Ctrl+Q** quits the app. Launching the app again while it runs
brings up the running window.

**Settings → Appearance → Window** controls the tray icon. **Show icon in tray** is on by default; the icon's
menu has **Open** and **Quit**. With **Close window to tray** on, closing the window hides it and
the app keeps running until **Quit**. The tray needs a StatusNotifierItem host in the desktop
session (KDE Plasma, Xfce, or GNOME with the AppIndicator extension) and the
`libayatana-appindicator3-1` library, which the package recommends. Without them both settings are
off and closing the window quits the app. If the tray goes away while the window is hidden, the
window comes back.

## Settings

Settings opens a category menu. Appearance contains theme, language and tray options;
Privacy links to separate Blocked and Passed lists. Notifications and Photos have their
own preferences. Account contains IDs and devices; Storage and node controls
remain together. Back returns to the parent menu and restores keyboard focus. Changes
to switch controls apply immediately; node limits still use the explicit Save button.
Photos shows a numeric cache budget (1–10240 MiB), measured usage and **Clear cache…**.
A lower budget, disabling retention or clearing asks first. Disabling keeps your chosen
budget. This affects retained photo and individual-sticker originals, not chat history or saved packs.
After an uncertain error, **Refresh cache usage** is required before another change.
Collection links show totals. Their separate screens search local names and IDs
(device keys for Devices), display up to 32 rows, and offer Previous/Next and Refresh.
List errors appear on that screen; Refresh retries the read.

**Settings → Account → IDs on this device** lists local IDs with their key storage kind and marks
the active one. If the list cannot be read, use **Refresh list** before removing an ID.
The list and the picker show a short Peer ID like a git hash: "@" and the last 6
characters, longer when another local ID ends the same way; hover a row for the full ID. **Add a new ID** opens the explicit key-storage choice with its backup
warning; **Switch or add an ID** opens the existing picker. On both, **Cancel** returns to
the open ID. These ID actions live only in Settings, and on the recovery screen for a
key that cannot be opened. **Remove this ID…**, in the active ID's row, shows
the selected Peer ID and storage mode and explains the loss of local chats, matches and likes.
It shows a backup warning when applicable and requires a separate checkbox before
Remove is enabled. Before removing the last local file key, the dialog tells you how to back up
the ID folder. If publication status cannot be checked, close the dialog and try again.
Cancel closes the dialog and leaves Settings open without deleting anything.

**Storage**, in the Node category, shows the ID folder, the open ID's message store
(`client.db`) and its size, the network-help node store against its disk limit with a bar, and
the free space on that disk. It refreshes every 10 seconds while Settings is open. A size it cannot
read says "Unavailable" rather than 0; the node store does so until the node first runs.

The status bar at the bottom of the window shows the data received and sent since the app started
and the size of the message store, refreshed every 2 seconds. Traffic says "unavailable" until the
app first connects (a search, a profile publish or a network Check). It counts dyapp requests and
replies only, not connection, encryption or gossip overhead.

**Settings → Network** keeps its edits and Check results while you visit other areas. An
unsuccessful Check leaves the prior active network unchanged.

## Connect to a network

In **Settings → Network**, enter the bootstrap nodes you were given, one `host:port` per line
(IPv6 in brackets, optionally `/<peer ID>` to pin the node), and the network name, blank for the
public network. **Check and connect** saves the rows and dials each one; every row shows its own
result. When at least one node of that network answers, these become the active settings at once.
Otherwise an error, with the rows in its collapsed **Details**, says nothing changed; a failed or
cancelled check keeps the previous network. The rows and settings belong to the open ID and
stay in its folder; checking never changes the ID key.

At launch the app dials the active network. The indicator next to the network name in the sidebar
header is green when connected and gray when offline. An unnamed active network shows **Public
network**, and an identity without an active configuration shows **Network not configured**.
Select the network name to open **Settings → Network**. Below 641 px the top bar also shows
the connection state.

## Public profile

Choose any of the fourteen profile values, or leave every value at **Not published**. Height (50 to
272 cm), **About** (up to 500 characters shown as plain text) and birth year, month and day are each
optional. **Who you are looking for** takes the genders you seek and a partner age range (18 to
120, either end may stay empty), all public and optional. **Not looking now** publishes only that
state: saving with it on clears these choices, and mutual searches leave you out. **Save draft**
keeps the values for this
ID across
restarts. **Preview public profile** lists the selected fields and exact birth-date parts,
shows the possible age range (or **Age unknown**), and warns that others may copy published
data. A full date has an additional disclosure warning.

To publish, review the current preview and acknowledge that public data may remain available
after deletion. Separately confirm you are 18 or older for this attempt, then choose
**Publish profile**. Editing the form or completing an attempt clears both confirmations.
The app saves the current form, solves the profile puzzle and publishes to an active node;
it checks the signed readback before reporting the version, then sends the profile to up to two
search nodes so others can find it. The app sends a new version to search at most every ten minutes:
until then the profile page says in how many minutes the changes appear in search, and the app
sends them when that time ends or on the next start. You can stop puzzle work without
losing the draft or its progress. A network failure keeps the draft for retry; when no node of the
active network answered, the error shows **Open Network**, which opens **Settings → Network**. A supplied
birth date must be valid and, when it includes a year, must not allow an age under 18.

## Find people

In the employer filter, add and remove companies individually. To add several names,
paste one per line and choose **Add**. Semicolons remain part of a name. For an old
semicolon-separated list, choose **Import semicolon list**. The filter hides results
on your device.

**Search** asks up to three search nodes of the active network for a sample of published
profiles. A sample is not a complete list, and profile fields are what each person states about
themselves. The app checks every profile's signature and filters before showing it and drops the
rest. After the first sample, filters appear for the fields every reached node offers: an age
range (18 or older), a height range in centimetres (either end may stay empty; a height filter
leaves out profiles without a height), a two-letter country code and the profile values (a chosen
value leaves out profiles that did not state it; **About** is not searched). **Only people
looking for someone like me** shows profiles that seek your gender and age, and leaves out profiles
with no gender or no age bound chosen. It tells the search nodes your gender and age for that
search and needs both in your saved profile, with a birth date that gives your exact age. The
filters you set stay in the form. Each result shows the Peer ID; open it to see the public fields.

While a search runs, **Cancel** returns to the search form and leaves the filters available for a
new request. The cancelled request can finish in the background without updating the results. An empty
sample means it contained no verified matches, not that none exist. When some nodes fail, the
matches found are kept, each node problem is listed (no node, unreachable, timeout, busy with the
seconds to wait, an unsolved puzzle or a forged reply) and **Retry** asks again. When no node of
the active network answered, the error shows **Open Network** instead of Retry. **Load another
sample** starts a fresh query. **Load more results** continues the current query and keeps
matched profiles already shown.

## Run a node

While the window is open, the app can run a store and search node for the open ID on its
active network ([embedded node](../design/desktop-runtime-lifecycle.md#why-the-desktop-node-runs-in-the-app)). It is off by default. When
on, it uses up to 1 GiB of disk by default (a quarter for profiles, half for mailboxes, a quarter
for the search index) and 64 connections, and keeps its own node key and stores in the
ID's folder. Switching IDs stops the previous ID's node; removing an
ID removes its node files too.

Turn it on in **Settings → Help the network**: tick the box, set the disk limit in MB (at least 4)
and the connection limit, then **Save node settings**. The status line shows the node ID while it
runs, says it waits for a network when none is active yet, or shows why it did not start.

## Build

```sh
make prepare  # once: the Docker images
make deb      # → build/deb/dyapp_<version>_<arch>.deb and dyapp-<version>-<machine>-linux-gnu.tar.gz
```

Both are built in Debian 12, so they run on Debian 12 and newer systems with glibc 2.36 or later.
`make deb` installs each on a clean Debian 12 and opens and closes the window under Xvfb.
The [Linux package acceptance workflow](../../.github/workflows/linux-package-acceptance.yml)
also extracts and launches the built tarball on Ubuntu 24.04.

## Download and verify

Download the Debian package or tarball and `SHA256SUMS`
from the same [GitHub release](https://github.com/abbat/dyapp/releases/tag/v0.0.1).
The release packages are for x86-64. In the download directory, set `file` to the
one you chose and run both checks before installing. The first must print `OK` for
that file. The second requires GitHub CLI and verifies the build workflow and tag.

```sh
file=dyapp_0.0.1_amd64.deb
# For the tarball: file=dyapp-0.0.1-x86_64-linux-gnu.tar.gz
awk -v file="$file" '$2 == file { print; count++ } END { exit (count != 1) }' SHA256SUMS > "$file.sha256" &&
    sha256sum --strict -c "$file.sha256" &&
    gh attestation verify "$file" --repo abbat/dyapp \
        --signer-workflow abbat/dyapp/.github/workflows/release.yml \
        --source-ref refs/tags/v0.0.1
```

The same release provides `dyapp-0.0.1.spdx.json`, the SPDX inventory of the Linux
client's Rust dependencies. To check its checksum, use that filename in the
`SHA256SUMS` check above. Download it and verify its build provenance with GitHub CLI.

```sh
gh release download v0.0.1 --repo abbat/dyapp --pattern 'dyapp-0.0.1.spdx.json'
gh attestation verify dyapp-0.0.1.spdx.json --repo abbat/dyapp \
    --signer-workflow abbat/dyapp/.github/workflows/release.yml \
    --source-ref refs/tags/v0.0.1
```

## Install the package

```sh
sudo apt install ./dyapp_0.0.1_amd64.deb
```

`apt` pulls the dependencies: WebKitGTK 4.1 (`libwebkit2gtk-4.1-0`) and GTK 3. The package installs
`/usr/bin/dyapp`, a menu entry (`/usr/share/applications/dyapp.desktop`), an icon, and
AppStream metadata (`/usr/share/metainfo/io.github.abbat.dyapp.metainfo.xml`). The launcher and
software-center summary have Russian translations; the package's Debian `Description` remains
English. Remove it with `sudo apt remove dyapp`.

## Install from the tarball

The tarball holds `dyapp`, `dyapp.desktop`, `dyapp.png` and `LICENSE`. Install the libraries first
(Debian and Ubuntu: `sudo apt install libwebkit2gtk-4.1-0 libayatana-appindicator3-1`), then:

```sh
tar -xzf dyapp-0.0.1-x86_64-linux-gnu.tar.gz
./dyapp-0.0.1-x86_64-linux-gnu/dyapp
```

For a menu entry, copy `dyapp` to `~/.local/bin/`, `dyapp.desktop` to
`~/.local/share/applications/` and `dyapp.png` to `~/.local/share/icons/hicolor/32x32/apps/`.
The menu entry uses `Exec=dyapp`, so the desktop session must have `~/.local/bin`
in its `PATH`. If the menu entry cannot find the executable, use its absolute path
in the `Exec=` line of your copied `dyapp.desktop`.
