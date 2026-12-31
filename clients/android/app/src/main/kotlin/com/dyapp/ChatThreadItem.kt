package com.dyapp

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import uniffi.dyapp.ChatItem
import uniffi.dyapp.ChatMessage
import uniffi.dyapp.ChatState

@Composable
internal fun ChatThreadItem(item: ChatItem, me: String, context: ChatThreadContext) {
    when (item) {
        is ChatItem.Sticker -> {
            val own = item.sticker.author == me
            Column(
                Modifier.fillMaxWidth(),
                horizontalAlignment = if (own) Alignment.End else Alignment.Start,
            ) {
                if (own) {
                    StickerMessageMenu(item.sticker, { context.form.busy }) { ChatStickerBubble(item.sticker) }
                } else {
                    ChatStickerBubble(item.sticker)
                }
                MessageReactions(item.sticker, context.actions)
            }
        }
        is ChatItem.Photo -> {
            ChatPhotoBubble(item.photo, item.photo.author != me && context.state != ChatState.OPEN)
            MessageReactions(item.photo, context.actions)
        }
        is ChatItem.Text -> {
            ChatTextItem(item.message, me, context)
        }
    }
}

@Composable
private fun ChatTextItem(message: ChatMessage, me: String, context: ChatThreadContext) {
    val own = message.author == me
    Column(
        Modifier.fillMaxWidth(),
        horizontalAlignment = if (own) Alignment.End else Alignment.Start,
    ) {
        if (changeable(message, me) || hasForwardAction(message)) {
            MessageMenu(message, context.form, chatWritable(context.state)) { ChatBubble(message, own, it) }
        } else {
            ChatBubble(message, own, Modifier)
        }
        MessageReactions(message, context.actions)
    }
}

internal data class ChatThreadContext(
    val form: ChatForm,
    val state: ChatState?,
    val actions: ChatActions,
)
