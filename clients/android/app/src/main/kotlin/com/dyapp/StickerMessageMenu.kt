package com.dyapp

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.key
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.res.stringResource
import kotlinx.coroutines.CoroutineStart
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import uniffi.dyapp.ChatSticker

/** Only Delete is a sticker action; native full-key selection authorizes every confirmed operation. */
@Composable
internal fun StickerMessageMenu(
    sticker: ChatSticker,
    busy: () -> Boolean,
    actions: ChatActions,
    bubble: @Composable () -> Unit,
) {
    val source = LocalChatStickerSource.current
    val delete = source?.delete
    if (source == null || delete == null) {
        bubble()
        return
    }
    key(source.owner, stickerKey(sticker)) {
        val state = remember { StickerDeletePresentation() }
        val scope = rememberCoroutineScope()
        DisposableEffect(state) { onDispose { state.retire() } }
        val confirm: (Any) -> Unit = { token ->
            if (scope.isActive && !busy()) {
                scope.launch(start = CoroutineStart.UNDISPATCHED) { state.confirm(token) { delete(sticker) } }
            }
        }
        Column {
            val menu = ReactionMenu(
                ReactionTarget(sticker.groupId, sticker.author, sticker.id),
                sticker.reactions,
                actions.onReact,
            )
            StickerOwnMenu(state, busy, menu, bubble)
            StickerDeleteStatus(state)
        }
        StickerDeleteDialog(sticker, state, confirm, busy())
    }
}

@Composable
private fun StickerOwnMenu(
    state: StickerDeletePresentation,
    busy: () -> Boolean,
    menu: ReactionMenu,
    bubble: @Composable () -> Unit,
) {
    ReactionLongPress(
        menu,
        bubble = { modifier ->
            Box(modifier.testTag("own-sticker-menu-target")) { bubble() }
        },
    ) { dismiss ->
        val ask = {
            dismiss()
            if (!busy()) state.ask()
        }
        Column(Modifier.testTag("sticker-message-menu")) {
            DropdownMenuItem(
                text = { Text(stringResource(R.string.chat_delete)) },
                onClick = ask,
                Modifier.testTag("sticker-message-delete").applicationClick(ask),
                enabled = state.editable && !busy()
            )
        }
    }
}
