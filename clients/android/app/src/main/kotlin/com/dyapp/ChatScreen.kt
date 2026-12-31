package com.dyapp

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.MutableState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.SemanticsPropertyKey
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import uniffi.dyapp.ChatHistory
import uniffi.dyapp.ChatMessage
import uniffi.dyapp.ChatState
import uniffi.dyapp.ContactNameView

/** Snapshot completion is independent of whether that conversation permits composing. */
internal val chatHistoryStateKey = SemanticsPropertyKey<ChatState>("ChatHistoryState")
internal val chatMessageGroupKey = SemanticsPropertyKey<ChatItemKey>("ChatMessageGroup")

private const val STATUS_TAG = "chat-status"
private const val META_SEPARATOR = " | "
private const val COMPOSER_MAX_LINES = 5

/** A line under the thread: a failure carries [details] and keeps the draft; a queued send has none. */
internal class ChatStatus(val text: Int, val details: String?)

/**
 * The composer and the menus' state: [draft], the open [dialog], the [editing] and [deleting] targets as
 * [messageKey]s, the [held] draft and the name typed in [renaming] survive recreation; a change in
 * flight, its last outcome and the cleared note do not.
 */
internal class ChatForm(
    val draft: MutableState<String>,
    val dialog: MutableState<ChatDialog?> = mutableStateOf(null),
    val editing: MutableState<String?> = mutableStateOf(null),
    val deleting: MutableState<String?> = mutableStateOf(null),
    val held: MutableState<String> = mutableStateOf(""),
    val renaming: MutableState<String?> = mutableStateOf(null),
) {
    var oversizedDraft by mutableStateOf(false)
        private set
    var sending by mutableStateOf(false)
    var status by mutableStateOf<ChatStatus?>(null)

    /** Why the last name in [renaming] was not saved. */
    var renameError by mutableStateOf<ChatStatus?>(null)

    /** A clear, block or delete in flight; the menus wait for it. */
    var busy by mutableStateOf(false)
    var cleared by mutableStateOf(false)

    fun updateDraft(text: String) {
        oversizedDraft = chatTooLong(text)
        if (!oversizedDraft) draft.value = text
    }

    /** Loads [message] into the composer; a text typed before waits in [held]. */
    fun edit(message: ChatMessage) {
        val text = message.text.orEmpty()
        if (chatTooLong(text)) {
            oversizedDraft = true
            return
        }
        if (editing.value == null) held.value = draft.value
        draft.value = text
        oversizedDraft = false
        editing.value = messageKey(message)
        status = null
    }

    /** Ends an edit, or a sent draft: [held] is empty unless an edit put a typed text there. */
    fun restoreDraft() {
        updateDraft(held.value)
        held.value = ""
        editing.value = null
    }
}

/**
 * One conversation without the app bars: reloaded whenever [feed] reads the rows, so a received
 * text or a delivery update shows here too. Back returns to the Chats section.
 */
@Composable
@Suppress("LongParameterList") // The header opens the profile page and back leaves the chat.
@PrototypeKey("chat")
internal fun ChatScreen(
    opened: Opened.Ready,
    peer: String,
    feed: ChatFeed,
    onProfile: () -> Unit,
    onBack: () -> Unit,
) {
    val form = rememberOwnedChatForm(opened, peer)
    val snapshot = rememberChatSnapshot(feed, peer, form)
    val history = snapshot?.history
    val scope = rememberCoroutineScope()
    val photos = LocalPeerPhotos.current
    BackHandler(onBack = onBack)
    val actions = ChatActions(
        onReact = feed::react,
        onSend = { scope.sendDraft(form, feed, peer, history?.messages.orEmpty()) },
        onProfile = onProfile,
        onBack = onBack,
        onClear = { scope.clearChat(form, feed, peer) },
        onBlock = { scope.blockPeer(form, feed, peer, onBack) },
        onMute = { history?.let { scope.mutePeer(form, feed, peer, !it.muted) } },
        onRename = { scope.renamePeer(form, feed, peer, photos) },
        onForgetPacks = { scope.forgetSharedPacks(form, feed, peer) },
        onDelete = {
            history?.messages.orEmpty().byKey(form.deleting.value)?.let { scope.deleteMessage(form, feed, peer, it) }
        },
    )
    ChatClearScope(opened, peer) {
        ContactSafetyMarks(feed, listOf(peer)) { MediaChatContent(snapshot, peer, opened.peerId, form, actions) }
    }
}

/**
 * The chat as shown: the state's notices, the thread, the composer and the menu's dialogs. Stateless,
 * so that tests drive every chat state without a network.
 */
@Composable
@Suppress("LongParameterList") // Who talks, what is shown, what is typed and what the controls do.
internal fun ChatContent(peer: String, me: String, history: ChatHistory?, form: ChatForm, actions: ChatActions) {
    val state = history?.state
    // An edit goes out only while its message can still change, and only with a changed text.
    val edited = history?.messages.orEmpty().byKey(form.editing.value)
    val ready = form.editing.value == null ||
        edited != null && changeable(edited, me) && edited.text != form.draft.value
    FetchPeerProfiles(listOf(peer))
    val name = rememberContactNames(listOf(peer))[peer]
    Column(Modifier.fillMaxSize().safeDrawingPadding().testTag("chat")) {
        ChatBackBar(peer, name, actions) { ChatMoreMenu(form, history, name, actions.onMute) }
        ChatStateNotice(state, form)
        ChatThread(
            me,
            history,
            ChatThreadContext(form, history?.state, actions),
            Modifier.weight(1f),
        )
        Column(Modifier.padding(horizontal = Spacing.spacious), Arrangement.spacedBy(Spacing.compact)) {
            if (state == ChatState.REQUEST_SENT) Caption(stringResource(R.string.chat_first_wait))
            ChatStatusLine(form)
            if (form.oversizedDraft) Caption(stringResource(R.string.chat_too_long))
            if (form.editing.value != null) EditingLine(form)
        }
        ChatComposer(state, form, ready, actions.onSend)
    }
    ChatConfirm(form, actions, name)
}

@Composable
private fun ChatBackBar(peer: String, name: ContactNameView?, actions: ChatActions, menu: @Composable () -> Unit) {
    Row(
        Modifier.fillMaxWidth().padding(Spacing.compact),
        Arrangement.spacedBy(Spacing.compact),
        Alignment.CenterVertically,
    ) {
        IconButton(onClick = actions.onBack, Modifier.testTag("chat-back")) {
            Icon(painterResource(R.drawable.ic_back), stringResource(R.string.nav_chats))
        }
        Row(
            Modifier.weight(1f).testTag("chat-profile").clickable(onClick = actions.onProfile),
            Arrangement.spacedBy(Spacing.compact),
            Alignment.CenterVertically
        ) {
            PeerAvatar(peer, name)
            Column(Modifier.weight(1f)) {
                ContactLabel(
                    peer,
                    name,
                    Modifier.semantics { heading() },
                    style = MaterialTheme.typography.titleMedium
                )
                ChatPresenceLabel(peer)
                ContactSafetyMark(peer)
            }
        }
        menu()
    }
}

// The one-message rule matters before that message too, so it also shows in a new conversation.
@Composable
private fun ChatStateNotice(state: ChatState?, form: ChatForm) {
    val modifier = Modifier.padding(start = Spacing.spacious, end = Spacing.spacious, bottom = Spacing.compact)
    when (state) {
        ChatState.NONE, ChatState.REQUEST_SENT ->
            Caption(stringResource(R.string.chat_first_notice), modifier.testTag("chat-first-notice"))
        ChatState.REQUEST_RECEIVED -> Surface(
            modifier.fillMaxWidth(),
            RoundedCornerShape(Spacing.regular),
            MaterialTheme.colorScheme.tertiaryContainer
        ) {
            Column(
                Modifier.padding(Spacing.regular).testTag("chat-request-notice"),
                Arrangement.spacedBy(Spacing.compact),
            ) {
                Text(stringResource(R.string.chat_request_notice))
                OutlinedButton(
                    { form.dialog.value = ChatDialog.BLOCK },
                    Modifier.testTag("request-block"),
                    enabled = !form.busy
                ) { Text(stringResource(R.string.chat_block)) }
            }
        }
        ChatState.CLOSED ->
            Caption(stringResource(R.string.chat_closed_notice), modifier.testTag("chat-closed-notice"))
        else -> Unit
    }
}

@Composable
private fun ChatThread(
    me: String,
    history: ChatHistory?,
    context: ChatThreadContext,
    modifier: Modifier,
) {
    val messages = LocalChatItems.current ?: history?.messages.orEmpty().map { uniffi.dyapp.ChatItem.Text(it) }
    val cleared = context.form.cleared
    val list = rememberLazyListState()
    val configuration = LocalConfiguration.current
    val rows = remember(messages, configuration) { chatPresentationRows(messages) }
    // The cleared note comes first, so the last presentation row is one item further.
    LaunchedEffect(messages.size) {
        if (rows.isNotEmpty()) list.scrollToItem(rows.lastIndex + if (cleared) 1 else 0)
    }
    LazyColumn(
        modifier.fillMaxWidth().testTag("chat-thread").semantics {
            history?.let { this[chatHistoryStateKey] = it.state }
        },
        state = list,
        contentPadding = PaddingValues(Spacing.spacious),
    ) {
        if (cleared) {
            item {
                Caption(
                    stringResource(R.string.chat_cleared),
                    Modifier.testTag("chat-cleared-note").padding(bottom = Spacing.compact),
                )
            }
        }
        items(rows, key = { it.key }) { row -> ChatThreadRow(row, me, context) }
    }
}

@Composable
private fun ChatThreadRow(row: ChatRow, me: String, context: ChatThreadContext) {
    when (row) {
        is ChatRow.Day -> Text(
            chatDayLabel(row.sentAtMs),
            Modifier.fillMaxWidth().testTag("chat-day-separator").semantics { heading() }
                .padding(bottom = Spacing.compact),
            color = MaterialTheme.colorScheme.onSurfaceVariant,
            textAlign = TextAlign.Center,
            style = MaterialTheme.typography.bodySmall,
        )
        is ChatRow.Message -> Column(
            Modifier.fillMaxWidth().semantics { this[chatMessageGroupKey] = row.groupKey }
                .padding(bottom = if (row.endsGroup) Spacing.compact else Spacing.tight),
        ) {
            ChatThreadItem(row.item, me, context)
        }
    }
}

@Composable
internal fun ChatBubble(message: ChatMessage, own: Boolean, modifier: Modifier) {
    Surface(
        modifier.padding(start = if (own) 48.dp else 0.dp, end = if (own) 0.dp else 48.dp),
        RoundedCornerShape(Spacing.regular),
        if (own) MaterialTheme.colorScheme.primaryContainer else MaterialTheme.colorScheme.surfaceContainer,
    ) {
        Column(Modifier.padding(Spacing.regular), Arrangement.spacedBy(Spacing.tight)) {
            val shared = sharedProfilePeer(message)
            if (shared == null) {
                Text(
                    chatPreview(message),
                    Modifier.fillMaxWidth().testTag("chat-message-text"),
                    style = androidx.compose.material3.LocalTextStyle.current.copy(
                        lineBreak = androidx.compose.ui.text.style.LineBreak.Simple
                    )
                )
            } else {
                SharedProfileCard(shared)
            }
            ChatLinkHosts(message)
            chatMeta(message).takeIf { it.isNotEmpty() }?.let { Caption(it) }
            if (own) DeliveryMarker(message)
        }
    }
}

@Composable
private fun chatMeta(message: ChatMessage): String = listOfNotNull(
    chatClock(message.sentAtMs),
    stringResource(R.string.chat_edited).takeIf { message.edited && !message.deleted },
).joinToString(META_SEPARATOR)

@Composable
private fun ChatStatusLine(form: ChatForm) {
    val status = form.status
    val line = Modifier.testTag(STATUS_TAG).semantics { liveRegion = LiveRegionMode.Polite }
    when {
        form.sending -> Caption(stringResource(R.string.chat_sending), line)
        status == null -> Unit
        status.details == null -> Caption(stringResource(status.text), line)
        else -> ErrorNotice(
            stringResource(status.text),
            STATUS_TAG,
            status.details,
            "chat-details",
            "copy-chat-details"
        )
    }
}

@Composable
private fun ChatComposer(state: ChatState?, form: ChatForm, ready: Boolean, onSend: () -> Unit) {
    val text = form.draft.value
    ChatMediaControls(state, form)
    Row(
        Modifier.fillMaxWidth().padding(Spacing.spacious),
        Arrangement.spacedBy(Spacing.compact),
        Alignment.CenterVertically,
    ) {
        // Read-only rather than disabled while sending, so the keyboard stays for the next text.
        OutlinedTextField(
            text,
            form::updateDraft,
            Modifier.weight(1f).testTag("chat-input"),
            enabled = chatWritable(state),
            readOnly = form.sending,
            placeholder = { Text(stringResource(R.string.chat_placeholder)) },
            maxLines = COMPOSER_MAX_LINES,
        )
        IconButton(
            onClick = onSend,
            Modifier.testTag("chat-send"),
            enabled = !form.sending && !form.oversizedDraft && ready && chatSendable(state, text),
        ) {
            Icon(painterResource(R.drawable.ic_send), stringResource(R.string.chat_send))
        }
    }
}
