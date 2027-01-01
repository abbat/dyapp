package com.dyapp

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.compositionLocalOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import uniffi.dyapp.ChatMessage
import uniffi.dyapp.GroupEventKind
import uniffi.dyapp.GroupSystemEvent
import uniffi.dyapp.GroupView

internal val LocalGroupFeedSource = compositionLocalOf<GroupFeedSource?> { null }

@Composable
@PrototypeKey("group-history")
internal fun GroupScreen(
    opened: Opened.Ready,
    group: GroupView,
    feed: ChatFeed,
    onBack: () -> Unit,
) {
    val model = LocalGroupFeedSource.current ?: remember(opened, group) { GroupFeedModel(opened, group) }
    val snapshot by produceState<GroupSnapshot?>(null, model, feed.version) {
        value = withContext(Dispatchers.IO) {
            runCatching { model.read() }.getOrElse {
                GroupSnapshot(group, emptyList(), emptyList(), emptyList(), failed = true)
            }
        }
    }
    val current = snapshot
    when {
        current == null -> {
            Caption(stringResource(R.string.view_loading))
        }
        current.failed -> {
            Caption(stringResource(R.string.groups_load_failed))
        }
        else -> {
            LaunchedEffect(current) {
                runCatching { withContext(Dispatchers.IO) { model.markRead() } }
            }
            GroupContent(current, onBack, feed::react) {
                GroupAdministration(opened, group, feed)
            }
        }
    }
}

@Composable
internal fun GroupContent(
    snapshot: GroupSnapshot,
    onBack: () -> Unit,
    onReact: ReactionAction = { _, _, _ -> error("reaction is not wired") },
    administration: (@Composable () -> Unit)? = null,
) {
    val group = snapshot.group
    BackHandler(onBack = onBack)
    Column(Modifier.fillMaxSize().safeDrawingPadding().testTag("group-history")) {
        IconButton(onBack, Modifier.testTag("group-back")) {
            Icon(painterResource(R.drawable.ic_back), stringResource(R.string.view_back))
        }
        Text(
            group.name,
            style = MaterialTheme.typography.headlineSmall,
            modifier = Modifier.fillMaxWidth().semantics { heading() },
        )
        if (group.description.isNotBlank()) Text(group.description)
        administration?.invoke()
        GroupRows(snapshot, onReact)
    }
}

@Composable
private fun GroupRows(snapshot: GroupSnapshot, onReact: ReactionAction) {
    LazyColumn {
        items(snapshot.messages, key = { it.id.contentToString() }) { message ->
            GroupMessageRow(message, onReact)
        }
        items(snapshot.events, key = { it.eventOrder }) { event ->
            GroupEvent(event)
        }
        items(snapshot.mentions, key = { it.messageId.contentToString() }) { mention ->
            Column(Modifier.fillMaxWidth().testTag("group-mention")) {
                Caption(stringResource(R.string.groups_mentions))
                Text(shortPeerId(mention.author))
                if (mention.unread) Caption(stringResource(R.string.groups_unread_mention))
            }
        }
    }
}

@Composable
private fun GroupMessageRow(message: ChatMessage, onReact: ReactionAction) {
    Column(Modifier.fillMaxWidth().testTag("group-message")) {
        Caption(shortPeerId(message.author))
        val text = message.text
        if (text == null) {
            Text(stringResource(R.string.chats_deleted))
        } else {
            val menu = ReactionMenu(
                ReactionTarget(message.groupId, message.author, message.id),
                message.reactions,
                onReact,
            )
            ReactionLongPress(menu, bubble = { Text(text, it) })
            MessageReactions(message, onReact)
        }
    }
}

@Composable
private fun GroupEvent(event: GroupSystemEvent) {
    val target = event.target?.let(::shortPeerId) ?: shortPeerId(event.actor)
    val action = when (event.kind) {
        is GroupEventKind.Created -> stringResource(R.string.groups_event_created)
        is GroupEventKind.MemberAdded -> stringResource(R.string.groups_event_member_added, target)
        is GroupEventKind.MemberRemoved -> stringResource(R.string.groups_event_member_removed, target)
        is GroupEventKind.MemberBanned -> stringResource(R.string.groups_event_member_banned, target)
        is GroupEventKind.Neutral -> stringResource(R.string.groups_event_neutral)
    }
    Column(Modifier.fillMaxWidth().testTag("group-event")) {
        Caption(stringResource(R.string.groups_feed))
        Text(shortPeerId(event.actor))
        Text(action)
    }
}
