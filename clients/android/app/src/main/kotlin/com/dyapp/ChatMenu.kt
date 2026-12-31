package com.dyapp

import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.Saver
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.onLongClick
import androidx.compose.ui.semantics.semantics
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import uniffi.dyapp.ChatBlock
import uniffi.dyapp.ChatHistory
import uniffi.dyapp.ChatMessage
import uniffi.dyapp.ChatRevocation
import uniffi.dyapp.ContactNameView

internal typealias ReactionAction =
    (ReactionTarget, String, Boolean) -> Result<uniffi.dyapp.ChatSubmission>

/** What the chat's controls do: the screen wires them to the feed, tests count the calls. */
@Suppress("LongParameterList") // One callback per control; the class is what bundles them.
internal class ChatActions(
    val onReact: ReactionAction = { _, _, _ -> error("reaction is not wired") },
    val onSend: () -> Unit,
    val onProfile: () -> Unit,
    val onBack: () -> Unit,
    val onClear: () -> Unit,
    val onBlock: () -> Unit,
    val onDelete: () -> Unit = {},
    val onMute: () -> Unit = {},
    val onRename: () -> Unit = {},
    val onForgetPacks: () -> Unit = {},
)

/** Which confirmation the chat shows; saved, so a rotation keeps it open. */
internal enum class ChatDialog { CLEAR, BLOCK, FORGET_PACKS }

private val chatDraftSaver = Saver<String, String>(
    save = { it.takeUnless(::chatTooLong) },
    restore = { it.takeUnless(::chatTooLong) },
)

/** The chat's [ChatForm] with its saveable parts kept across recreation. */
@Composable
internal fun rememberChatForm(owner: Opened.Ready): ChatForm {
    val draft = rememberSaveable(owner, stateSaver = chatDraftSaver) { mutableStateOf("") }
    val dialog = rememberSaveable(owner) { mutableStateOf<ChatDialog?>(null) }
    val editing = rememberSaveable(owner) { mutableStateOf<String?>(null) }
    val deleting = rememberSaveable(owner) { mutableStateOf<String?>(null) }
    val held = rememberSaveable(owner, stateSaver = chatDraftSaver) { mutableStateOf("") }
    val renaming = rememberSaveable(owner) { mutableStateOf<String?>(null) }
    return remember(owner) { ChatForm(draft, dialog, editing, deleting, held, renaming) }
}

/** `chat-more` and its menu; the dialogs belong to the screen, which [ChatForm.dialog] opens. */
@Composable
internal fun ChatMoreMenu(form: ChatForm, history: ChatHistory?, name: ContactNameView?, onMute: () -> Unit) {
    var open by remember { mutableStateOf(false) }
    Box {
        IconButton({ open = true }, Modifier.testTag("chat-more"), enabled = !form.busy) {
            Icon(painterResource(R.drawable.ic_more), stringResource(R.string.chat_more))
        }
        DropdownMenu(open, { open = false }, Modifier.testTag("chat-menu")) {
            RenameMenuItem(form, name) { open = false }
            ChatStateMenu(form, history, onMute) { open = false }
        }
    }
}

/** The open confirmation: clearing is local only, and a block closes the chat; Unblock sits in Settings. */
@Composable
internal fun ChatConfirm(form: ChatForm, actions: ChatActions, name: ContactNameView?) {
    key(form) {
        ClearOrBlockConfirm(form, actions, name)
        if (form.renaming.value != null) RenameDialog(form, actions.onRename)
        ChatDeleteConfirm(form, actions)
    }
}

/** `msg-menu` on a long press of an own live text: edit while the chat takes text, delete always. */
@Composable
internal fun MessageMenu(
    message: ChatMessage,
    form: ChatForm,
    writable: Boolean,
    bubble: @Composable (Modifier) -> Unit,
) {
    var open by remember { mutableStateOf(false) }
    val label = stringResource(R.string.msg_menu)
    Box {
        bubble(
            Modifier.pointerInput(Unit) { detectTapGestures(onLongPress = { open = true }) }
                .semantics {
                    onLongClick(label) {
                        open = true
                        true
                    }
                }
        )
        DropdownMenu(open, { open = false }, Modifier.testTag("msg-menu")) {
            MessageMenuItems(message, form, writable) { open = false }
        }
    }
}

/** Says the composer holds an edit; cancel gives back the text typed before it. */
@Composable
internal fun EditingLine(form: ChatForm) {
    Row(
        Modifier.fillMaxWidth().testTag("chat-editing"),
        Arrangement.spacedBy(Spacing.compact),
        Alignment.CenterVertically,
    ) {
        Caption(stringResource(R.string.chat_editing), Modifier.weight(1f))
        TextButton(form::restoreDraft, Modifier.testTag("chat-edit-cancel"), enabled = !form.sending) {
            Text(stringResource(R.string.remove_cancel))
        }
    }
}

/** A confirmation dialog tagged `[tag]-dialog` with `[tag]-confirm` and `[tag]-cancel`. */
@Composable
@Suppress("LongParameterList") // The dialogs differ in each of these.
internal fun Confirm(
    tag: String,
    title: Int,
    texts: List<Int>,
    action: Int,
    onCancel: () -> Unit,
    admitted: () -> Boolean = { true },
    onConfirm: () -> Unit,
) {
    val guarded = rememberConfirmation(admitted, onCancel, onConfirm)
    AlertDialog(
        onDismissRequest = guarded.cancel,
        modifier = Modifier.testTag("$tag-dialog"),
        title = { Text(stringResource(title)) },
        text = {
            Column(verticalArrangement = Arrangement.spacedBy(Spacing.compact)) {
                for (text in texts) Text(stringResource(text))
            }
        },
        confirmButton = {
            ConfirmAction("$tag-confirm", action, guarded.enabled, guarded.confirm)
        },
        dismissButton = {
            ConfirmAction("$tag-cancel", R.string.remove_cancel, guarded.enabled, guarded.cancel)
        },
    )
}

/** Clears the chat; the note replaces the thread's start, a failure says why. */
internal fun CoroutineScope.clearChat(form: ChatForm, feed: ChatFeed, peer: String) {
    form.busy = true
    launch {
        withContext(Dispatchers.IO) { feed.clear(peer) }
            .onSuccess {
                form.cleared = true
                form.status = null
            }
            .onFailure { form.status = ChatStatus(R.string.chat_clear_failed, it.toString()) }
        form.busy = false
    }
}

/** Mutes or unmutes the peer; the history read after it relabels the item, a failure says why. */
internal fun CoroutineScope.mutePeer(form: ChatForm, feed: ChatFeed, peer: String, muted: Boolean) {
    form.busy = true
    launch {
        withContext(Dispatchers.IO) { feed.mute(peer, muted) }
            .onSuccess { form.status = null }
            .onFailure { form.status = ChatStatus(R.string.chat_mute_failed, it.toString()) }
        form.busy = false
    }
}

/** The last block's outcome on Chats: a pending revocation says why; the block itself holds either way. */
@Composable
internal fun BlockedNote(block: ChatBlock) {
    val tag = "chats-blocked-note"
    val text = stringResource(revocationText(block.revocation))
    Column(Modifier.padding(Spacing.spacious)) {
        if (block.revocation == ChatRevocation.PENDING) {
            ErrorNotice(text, tag, block.detail.orEmpty(), "chats-blocked-details", "copy-chats-blocked-details")
        } else {
            Caption(text, Modifier.testTag(tag).semantics { liveRegion = LiveRegionMode.Polite })
        }
    }
}

/** Blocks the peer and leaves the chat, whose row is gone; a failure stays in the chat and says why. */
internal fun CoroutineScope.blockPeer(form: ChatForm, feed: ChatFeed, peer: String, onBack: () -> Unit) {
    form.busy = true
    launch {
        withContext(Dispatchers.IO) { feed.block(peer) }
            .onSuccess { onBack() }
            .onFailure { form.status = ChatStatus(R.string.chat_block_failed, it.toString()) }
        form.busy = false
    }
}
