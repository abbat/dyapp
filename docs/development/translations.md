# Shared translation catalogue

Canonical language sources are `i18n/en.json` and `i18n/ru.json`, with typed native
bindings in `i18n/catalogue.json`. Their import preserves every existing native text and key.
Android XML, desktop JSON and the Apple String Catalog are generated from these sources;
`rust-check.sh web-check` checks all committed outputs without changing them.
Native builds consume these committed resources and do not need Python.

The interface copy inventory in `i18n/interface-copy-inventory.csv` records client,
screen, recovery action and review disposition for error and empty-state messages.
`tests/test_i18n.py` checks its canonical bindings and requires the inventory
to match the reviewed candidate set in both directions. It detects candidates
using canonical and native key names and English wording. Keep the explicit set
of runtime-only candidates in that test when call-site review finds neutral
identifiers and wording, such as a composer waiting for a reply.

The implemented projection helper is `tools/scripts/translation_templates.py`.
It accepts canonical text with named arguments, explicit string/integer argument types,
a target platform and native tokens for every argument. It emits a format template,
not user values; it never evaluates expressions.

Canonical fields use `{name}`. Reordering or repeating fields in a translation preserves
the declared arguments. Every declared argument must occur in each translation.
Empty text, invalid Unicode/XML characters, missing/unknown fields, attribute/index access,
conversions and format expressions are refused. Double braces represent literal braces.

Android bindings use positional `%1$s` or `%1$d`; Apple bindings use `%1$@`,
`%1$d` or `%1$lld`. Positions are unique and contiguous, and each token must match
the declared argument type. Desktop bindings use named `{field}` tokens and can retain
a native field name different from the canonical one. Different arguments cannot share
a native field. Literal desktop braces cannot impersonate a declared native argument.

For printf targets with arguments, literal percent signs are doubled; inserted native
tokens are kept intact. XML and native resource escaping belong to the subsequent
resource renderer, not this template projection.

`tests/test_translation_templates.py` exercises the actual current native positional
tokens, Unicode, repeated/reordered arguments, literal braces/percent signs and malformed
bindings. Run it through the Docker Python test inventory; SDK compilation and native UI
acceptance remain separate checks.

The source loader is `tools/scripts/translation_sources.py`. It reads `i18n/catalogue.json`
(schema 1: `default`, `languages`, `messages`) and one JSON text dictionary per configured
language. `languages` maps language tags to Android qualifiers; the default uses `values`.
Each message declares `arguments`, a semantic `context` and `bindings` from native keys to tokens.
Desktop-only messages may declare `plural` with the name of an integer argument.
Each language then supplies an object of CLDR cardinal forms with a required `other`
fallback. Every form uses the message's declared placeholders. The Desktop renderer
emits the form map and the client selects a form with `Intl.PluralRules` for the
active catalogue language. Keeping the forms in each language source lets word
order and inflection vary together. Android and Apple bindings still use strings.
Aliases are explicit. Android native keys retain existing mixed-case enum suffixes
(for example `profile_value_career_ambition_High`). Loading validates every language and placeholder:
duplicate keys, non-finite numbers, unsupported schema/fields, unsafe qualifiers, symlink/oversized
sources, missing/extra messages or language files and duplicate native bindings fail.
Language tags and Android qualifiers must also be unique without case, so generated paths
cannot collide on Windows or case-insensitive macOS filesystems.
The loader writes nothing; all configured languages and native bindings validate before output.

`translation_renderers.py` builds requested native outputs entirely in memory.
Android gets one `strings.xml` per configured qualifier, desktop gets one JSON file per language,
and Apple gets one xcstrings table containing all configured languages. Android also generates
`res/xml/app_languages.xml` from the same language inventory for the application-owned picker.
Native keys and values
are sorted deterministically; source language and translated-unit metadata remain explicit.
Android strings use AAPT quotes/escapes before XML encoding so whitespace, quotes, backslashes,
newlines and literal reference prefixes survive. Byte/golden tests verify those boundaries;
they do not replace actual Android resource compilation or native UI acceptance.
Inside the Docker check container, `python3 -B tools/scripts/generate-translations.py` generates
the selected native resources. `--root REPO` selects a source/output project (including a fixture
under `build/`); repeat `--platform android|apple|desktop` to limit migration scope.
`--check` writes nothing and returns 1 for differing/missing generated output; invalid sources,
unsafe destinations and unmanaged native translation files return 2.
Every source, output byte set and destination is validated before generation writes changed files.
The tool never deletes unmanaged catalogues. Android has one `strings.xml` per locale;
new hand-written feature catalogues are refused rather than silently omitted or deleted.

Edit canonical language sources and their explicit native bindings, then generate the affected
platforms in Docker. Shared messages use one semantic entry; platform wording/context is
marked in `context` and scoped keys. Preserve native resource names and argument contracts.
Desktop collection pagination uses a count label in English and Russian to keep the wording
valid for any number of entries.
Use the [client glossary](client-glossary.md) for user-facing terminology in both languages.
Android missing-key recovery names the selected ID explicitly in Russian and tells the user that
the app did not create a replacement key.
The Desktop Settings entry and destination share Account («Аккаунт»). Apple’s network
address help and invalid pin status both call the public node identifier Peer ID.
Use «Неважно» for the unset search choice shared by country and scale filters, whose
labels have different grammatical genders. The profile's seeking editor and its summary use
contextual direct-object choices. Standalone gender fields use their own labels.
For a passive inbox, explain what will appear and how it gets there. For example, the empty
profile-view list explains that it shows people who share their views. The empty Liked you list
explains whose profiles will appear there. Desktop explains who can send a message request in the
empty list. Mobile shows that explanation beside the section heading.
Use a separate key when recovery differs. Media-cache failures point to Retry reading cache
state on Android and on iOS before the first successful read. iOS points to Refresh cache state
when a previous snapshot exists. The Apple photo-download preference retries a read
of the saved choice, while the profile editor lets the person repeat a photo edit.
After an Android network activation failure, check failure or check with no reachable node, the
wizard directs the user to Retry connection and Network settings to Check and connect.
When validation requires an edit, the wizard names Check connection because editing clears the
previous check result and restores that label. Network settings still names Check and connect.
For mobile chat actions, name the failed action and where to retry when that depends on a menu.
When Apple cannot load Liked you, close and reopen that section to retry.
Label navigation by its destination. On Apple, the profile-view history closes to Privacy,
while a profile opened from history or Chats goes back to the previous screen.
If the chat cannot open, suggest going back and reopening it from the previous screen.
Apple search results and viewed profiles describe which details the screen can show.
The owner’s empty draft preview gives separate instructions for editing and saving.
The partial-search summary describes the incomplete sample. The localized details explain
whether the server timed out, rejected the request or returned results that could not be verified.
Desktop network read failures point to reopening Network. Draft save failures explain that the
form still holds the edits and that another edit retries saving. Check outcomes name Check and
connect after explaining what to correct. The shared details notice applies even when a node
answered but did not pass the check.
When Desktop cannot load Liked you or saved conversations, name the affected list and point to
reopening Chats. An empty first conversation explains the one-message limit using the same text
as Android and Apple.
A refused text invitation keeps the draft. A refused photo send asks the user to select the
photo again because sending clears the file selection.
When Desktop cannot confirm clearing a chat, tell the person to reopen it and check the history
before retrying. Cleanup of original photos can fail after the history has been cleared.
Private note errors name the local editor’s read retry or save and clear controls. An
unconfirmed change leaves the draft in the editor.
Name the affected collection. A failed save or removal refers to saved profiles. A failed opening
from Desktop’s received views offers reopening that profile from its row.
Android’s blocked-people list shows the localized revocation result and keeps raw revocation details
behind the Details button. Android device-list read errors point to Refresh list. On Apple, an
unverified device list points to Refresh devices. A
failed disconnect request retains its own warning about changes that may already have taken effect.
After a verified read, an empty Apple device list offers Refresh devices. The rows can come from
saved data when the network returns an older profile.
Apple device linking names the failed step. In an unconfirmed send or installation, the message
points to checking the existing result before trying again. An unreadable identity key points to
checking storage and reloading the identity list, including in the startup picker.
Android and Desktop startup errors name the local ID and show platform-specific recovery guidance.
Only promise that data was kept when every caller can establish that outcome.
Android app-lock setup names the failed action, either setting a PIN or turning on biometrics.
When an Apple network check connects to none of the addresses, the message points back to the
addresses and confirms the active connection is unchanged. When Android has no active network,
the status points to the address field and Check and connect. A network or Peer ID mismatch
points to the address rows. Desktop forwarding and profile sharing
use the same destination picker, which offers a retry or starting a chat if no destination appears.
The iOS cache-clear confirmation names the action **Clear cached originals**.
A QR image with no readable code points to another image or manual number comparison. On Desktop,
opening failures name the accepted PNG and JPEG formats, and size refusals name both file size
and pixel count limits.
On Android and Apple sticker rows, an unavailable image leaves the emoji and pack name visible.
On Desktop, a retryable original-photo download failure names the Download original action.
If the original is gone or cannot be opened, the message suggests using another copy if available.
Desktop captions describe when the original can still be downloaded. They omit the expiry
notice once a copy has been kept locally.
Desktop, Android and Apple use the same search empty-state heading and suggest changing a filter.
The heading describes the verified sample.
An empty Desktop publication preview points to Cancel and editing the draft to add details.
The Apple draft preview points back to the editor. Published profiles use neutral copy.
When Android or Apple blocks message notifications, name the system setting and the visible Allow
button that opens the permission prompt or system settings.
On Apple, a failed identity removal check tells the user that the identity is still on the device
and names the Retry action that reruns the checks.
On mobile, a publication refusal based on the saved birth date explains the age requirement and
points to correcting an inaccurate draft. If cancellation of a queued publication cannot be
confirmed, all clients offer a retry only if the cancellation action is still available.
In Android and Desktop device-link review, a failed thumbnail load names the Load thumbnail action
and explains that the source choice and photo references are still available.
When the desktop session has no system tray, Settings explains that the main window is still available.
A failed manual load uses the retry message. An iOS unit test checks the message selection from
the typed result without fetching media. The open pack has a separate action that names its
destination, the recent stickers list.
An empty mobile search describes the current sample and points to changing a filter and searching again.
Search errors distinguish a network with no search service from a partial failure and give the
corresponding recovery step. A busy search server uses a shared template with its wait time in
seconds. Unverified results explain why they were excluded. An unavailable mobile profile offers
to retry without asserting why it could not be loaded. An incomplete Liked you list explains
how to fetch the profiles again.
An Android search or liked-profile card without an age or country summary points to opening the profile.
Similar-looking text alone does not establish equivalent meaning: enum values, object-specific
actions and status referents can need separate entries even when their current text matches.
Add a language to `languages` and provide its complete source dictionary; there is no two-language
limit. Mapping metadata uses one complete entry per line to stay readable and within its bounded
source size; language dictionaries use sorted, indented JSON.
