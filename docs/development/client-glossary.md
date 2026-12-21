# Client glossary

Use these terms in app text and in steps that quote the interface.

| Concept | English | Russian |
| --- | --- | --- |
| Local entity backed by a key | ID, plural IDs | ID in every case and number. Use masculine agreement in the singular. |
| Public identifier derived from the key | Peer ID | Peer ID |
| Editable information people can publish or view | profile | профиль |
| Settings section for IDs and devices | Account | Аккаунт |

Distinguish creating an ID, editing its profile and copying its Peer ID. Name the key
explicitly when an action stores, copies or deletes it. A profile can be hidden from
search without removing its ID.

Use «включить» and «отключить» for features and preferences in Russian. Use
«остановить» when describing the action of stopping a running process. The repository
check scans the canonical Russian catalogue, prototype strings and Russian manuals
for the old disabling term. The translation generator check covers the native outputs.

## Why

The same ID can have local chats, settings and a profile. Naming the three concepts
separately helps users understand which data an action affects. The Latin labels ID
and Peer ID stay the same when users change the app language. In Russian recovery
and removal dialogs, name the affected data directly, for example «ключ этого ID»
or «профиль этого ID».
