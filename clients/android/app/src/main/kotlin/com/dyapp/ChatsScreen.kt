package com.dyapp

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Badge
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.collapse
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.expand
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import uniffi.dyapp.ChatMessage
import uniffi.dyapp.ChatRow
import uniffi.dyapp.ChatState
import uniffi.dyapp.ContactNameView
import uniffi.dyapp.FoundProfile
import uniffi.dyapp.GroupView
import java.text.DateFormat
import java.util.Date

/** The Chats section; the Liked you profiles come from the network, so only an open list fetches them. */
@Composable
@PrototypeKey("chats")
internal fun ChatsScreen(
    feed: ChatFeed,
    onOpen: (String) -> Unit,
    onGroup: (GroupView) -> Unit,
    onProfile: (FoundProfile) -> Unit,
) {
    val lists = feed.lists
    val liked = feed.liked
    val writes = remember(feed) { GroupWriteState() }
    val calls = remember(feed) { GroupWriteCalls(feed.opened, feed) }
    // Through the searcher when there is one, so the fetched profiles name and show those peers.
    val photos = LocalPeerPhotos.current
    LaunchedEffect(lists.likedOpen, liked) {
        if (lists.likedOpen && liked.isNotEmpty()) {
            lists.likedProfiles = withContext(Dispatchers.IO) {
                runCatching { photos?.profiles(liked) ?: feed.profiles(liked) }
            }
        }
    }
    val peers = feed.rows.map { it.peerId }.sorted()
    FetchPeerProfiles(peers)
    ContactSafetyMarks(feed, peers) {
        ChatsContent(
            feed.rows,
            liked,
            feed.groups,
            lists,
            onOpen,
            onGroup,
            onProfile,
            groupActions = { GroupWriteButtons(writes) },
        )
    }
    GroupWriteSubmission(writes, calls)
}

/** Liked you and message requests with counts from local data, then the conversations. */
@Composable
@Suppress("LongParameterList") // A stateless screen: its tests pass each list and route.
internal fun ChatsContent(
    rows: List<ChatRow>,
    liked: List<String>,
    groups: List<GroupView>,
    lists: ChatsLists,
    onOpen: (String) -> Unit,
    onGroup: (GroupView) -> Unit,
    onProfile: (FoundProfile) -> Unit,
    groupActions: (@Composable () -> Unit)? = null,
) {
    val (requests, conversations) = rows.partition { it.state == ChatState.REQUEST_RECEIVED }
    val peers = rows.flatMap { listOfNotNull(it.peerId, it.sharedProfilePeer()) }.distinct().sorted()
    val names = rememberContactNames(peers)
    Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).testTag("chats")) {
        lists.blocked?.let { BlockedNote(it) }
        ExpandableRow("chats-liked", R.string.chats_liked, R.string.chats_liked_text, liked.size, lists.likedOpen) {
            lists.likedOpen = !lists.likedOpen
        }
        if (lists.likedOpen) LikedList(liked, lists.likedProfiles, onProfile)
        ExpandableRow(
            "chats-requests",
            R.string.chats_requests,
            R.string.chats_requests_text,
            requests.size,
            lists.requestsOpen
        ) { lists.requestsOpen = !lists.requestsOpen }
        if (lists.requestsOpen) RequestList(requests, names, onOpen)
        groupActions?.invoke()
        GroupList(groups, onGroup)
        Conversations(conversations, names, onOpen)
        Caption(stringResource(R.string.chats_identity), Modifier.padding(Spacing.spacious))
    }
}

@Composable
@Suppress("LongParameterList") // The two rows differ in each of these.
private fun ExpandableRow(tag: String, title: Int, text: Int, count: Int, open: Boolean, toggle: () -> Unit) {
    Row(
        Modifier.fillMaxWidth().testTag(tag).clickable(role = Role.Button, onClick = toggle)
            .semantics {
                if (open) {
                    collapse {
                        toggle()
                        true
                    }
                } else {
                    expand {
                        toggle()
                        true
                    }
                }
            }
            .padding(horizontal = Spacing.spacious, vertical = Spacing.regular),
        Arrangement.spacedBy(Spacing.regular),
        Alignment.CenterVertically,
    ) {
        Column(Modifier.weight(1f)) {
            Text(stringResource(title), style = MaterialTheme.typography.titleSmall)
            Caption(stringResource(text))
        }
        Badge { Text(count.toString(), Modifier.testTag("$tag-count")) }
    }
}

@Composable
private fun GroupList(groups: List<GroupView>, onOpen: (GroupView) -> Unit) {
    if (groups.isEmpty()) return
    Text(stringResource(R.string.groups_title), style = MaterialTheme.typography.titleSmall)
    for ((index, group) in groups.withIndex()) {
        Text(
            group.name,
            Modifier.fillMaxWidth().testTag("group-${index + 1}").clickable { onOpen(group) },
        )
    }
}

// Closing and opening the list fetches again, so a failure needs no retry button of its own.
@Composable
private fun LikedList(liked: List<String>, fetch: Result<List<FoundProfile>>?, open: (FoundProfile) -> Unit) {
    Column(
        Modifier.fillMaxWidth().padding(horizontal = Spacing.spacious).testTag("chats-liked-list"),
        Arrangement.spacedBy(Spacing.regular)
    ) {
        val failure = fetch?.exceptionOrNull()
        when {
            liked.isEmpty() -> {
                Caption(stringResource(R.string.chats_none))
            }
            fetch == null -> {
                Caption(
                    stringResource(R.string.view_loading),
                    Modifier.semantics { liveRegion = LiveRegionMode.Polite }
                )
            }
            failure != null -> {
                LikedFailure(failure)
            }
            else -> {
                LikedProfiles(liked, fetch.getOrDefault(emptyList()), open)
            }
        }
    }
}

@Composable
private fun RequestList(requests: List<ChatRow>, names: Map<String, ContactNameView>, onOpen: (String) -> Unit) {
    Column(Modifier.testTag("chats-requests-list")) {
        if (requests.isEmpty()) {
            Caption(stringResource(R.string.chats_no_requests), Modifier.padding(horizontal = Spacing.spacious))
        }
        for ((index, row) in requests.withIndex()) {
            ChatListRow(
                row,
                names[row.peerId],
                Modifier.testTag("request-${index + 1}").clickable { onOpen(row.peerId) },
                row.sharedProfilePeer()?.let(names::get)
            )
        }
    }
}

@Composable
internal fun ChatListRow(
    row: ChatRow,
    name: ContactNameView?,
    modifier: Modifier,
    sharedName: ContactNameView? = null
) {
    Row(
        modifier.fillMaxWidth().padding(horizontal = Spacing.spacious, vertical = Spacing.regular),
        Arrangement.spacedBy(Spacing.regular),
        Alignment.CenterVertically,
    ) {
        PeerAvatar(row.peerId, name)
        Column(Modifier.weight(1f)) {
            ContactLabel(row.peerId, name, style = MaterialTheme.typography.titleSmall)
            ChatPresenceLabel(row.peerId)
            ContactSafetyMark(row.peerId)
            Text(
                chatListPreview(row.preview, sharedName),
                Modifier.testTag("chat-preview"),
                style = MaterialTheme.typography.bodyMedium
            )
            ChatListMetadata(row)
        }
    }
}

/** A count badge that reads as the number of unread messages. */
@Composable
internal fun UnreadBadge(count: ULong, modifier: Modifier) {
    val description = stringResource(R.string.chats_unread, count.toString())
    Badge(modifier.semantics { contentDescription = description }) { Text(count.toString()) }
}

@Composable
internal fun chatPreview(message: ChatMessage?): String = when {
    message == null -> stringResource(R.string.chats_no_messages)
    message.deleted -> stringResource(R.string.chats_deleted)
    message.forwarded -> stringResource(R.string.chats_forwarded, message.text.orEmpty())
    else -> message.text.orEmpty()
}

@Composable
internal fun chatTime(sentAtMs: ULong?): String? {
    val locale = LocalConfiguration.current.locales[0]
    return sentAtMs?.let {
        DateFormat.getDateTimeInstance(DateFormat.SHORT, DateFormat.SHORT, locale).format(Date(it.toLong()))
    }
}
