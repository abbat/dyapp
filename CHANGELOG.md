# Changelog

## 0.0.2

- Linux restores the tray icon when you turn its setting back on.
- Profile seeking options use wording that fits the question on Desktop, Android and iOS.
- Desktop backup paths and setup hints are easier to read.
- Russian app copy and client manuals use consistent labels for IDs and profiles.
- Startup errors name the local ID, and Desktop photo send and expiry notices explain the actual
  next step instead of claiming that a failed attachment remains selected or was deleted.
- The node releases per-peer connection bookkeeping after the final connection closes.
- On a named network, Desktop search can use an already-connected search node when discovery finds
  no reachable provider. Details show the stage when the search connection fails.
- Edit profile interests and employer exclusions as individual items, with support for pasting lists.
- Search and page through saved profiles on Desktop.
- Desktop puts Search and Chats first, moves network settings into Profile, and offers localized
  country choices in Search. The sidebar connection control no longer exposes the network name.
- Desktop loads complete profile photos and keeps identity names and verification prose readable.
- Desktop shows cached local-ID photo avatars in Settings and the switcher, retains letter fallbacks,
  and anchors the connection status to the avatar.
- Android gives Settings categories, Back, language and selectable choices larger touch targets.
- iOS Profile and cache-limit text grows with Dynamic Type, and Settings actions retain contrast.
- On Android, compare a contact’s safety number or scan a saved QR image before marking the contact
  verified. The safety screen keeps its data current as messages arrive.
- Revoke a contact’s permission to request previously shared sticker packs from the chat.
- Desktop keeps the keyboard focus outline visible in the sticker picker and around the contact
  safety button on narrow profiles.
- Open the privacy guide and the GitHub issue form from client settings.
- iOS keeps blocked and passed contact lists scoped to the selected ID. The Photos settings action
  labels grow with Dynamic Type.
- Windows keeps focus visible in high contrast.
- Desktop group chats support creating and joining groups, owner/admin membership and role management,
  invites and join approvals, plus group history and mentions.
- Android and iOS group chats support history, creating and joining groups, invites and join approvals,
  plus owner/admin membership and role management. Join requests stay in the durable outbox after a
  failed delivery.
- Desktop erases legacy credentials after a verified revocation and moves only allowlisted remnants
  into bounded local quarantine instead of deleting unrelated files.
- iOS hides app-switcher content even without a PIN and resumes node selection after returning to the
  foreground.
- Search excludes the active identity while preserving random samples, direct own-profile access and
  saved-profile behavior on Desktop, Android and iOS.
- Desktop conversations group same-author messages, use compact delivery/read markers and accessible
  action menus, keep long histories within the viewport and recover first-chat presentation states.
- Android and iOS group messages by author and day and use compact delivery/read and contact
  verification markers. Android also adds dismissible interest/company tags and structured contact labels.
- Desktop Settings uses leading Back/category icons and neutral count badges, while dismissible interest
  tags and avatar connection/photo badges remain visible and circular.
- Android and iOS require authentication for full-access identity operations.
- `dyappd status` suppresses informational `libp2p_swarm` peer IDs and emits plain diagnostic text.
- `dyappd info` writes JSON to standard output and reports only warnings and errors by default.

## 0.0.1
