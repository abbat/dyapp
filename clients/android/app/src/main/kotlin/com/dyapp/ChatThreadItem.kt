package com.dyapp

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import uniffi.dyapp.ChatItem
import uniffi.dyapp.ChatMessage
import uniffi.dyapp.ChatPhoto
import uniffi.dyapp.ChatState
import uniffi.dyapp.ChatSticker

@Composable
internal fun ChatThreadItem(item: ChatItem, me: String, context: ChatThreadContext) {
    when (item) {
        is ChatItem.Sticker -> ChatStickerItem(item.sticker, me, context)
        is ChatItem.Photo -> ChatPhotoItem(item.photo, me, context)
        is ChatItem.Text -> ChatTextItem(item.message, me, context)
    }
}

@Composable
private fun ChatStickerItem(sticker: ChatSticker, me: String, context: ChatThreadContext) {
    val own = sticker.author == me
    Column(
        Modifier.fillMaxWidth(),
        horizontalAlignment = if (own) Alignment.End else Alignment.Start,
    ) {
        if (own) {
            StickerMessageMenu(sticker, { context.form.busy }, context.actions) {
                ChatStickerBubble(sticker)
            }
        } else {
            val menu = ReactionMenu(
                ReactionTarget(sticker.groupId, sticker.author, sticker.id),
                sticker.reactions,
                context.actions.onReact,
            )
            ReactionLongPress(menu, bubble = { Box(it) { ChatStickerBubble(sticker) } })
        }
        MessageReactions(sticker, context.actions.onReact)
    }
}

@Composable
private fun ChatPhotoItem(photo: ChatPhoto, me: String, context: ChatThreadContext) {
    val menu = ReactionMenu(
        ReactionTarget(photo.groupId, photo.author, photo.id),
        photo.reactions,
        context.actions.onReact,
    )
    ReactionLongPress(
        menu,
        bubble = { modifier ->
            Box(modifier) {
                ChatPhotoBubble(photo, photo.author != me && context.state != ChatState.OPEN)
            }
        },
    )
    MessageReactions(photo, context.actions.onReact)
}

@Composable
private fun ChatTextItem(message: ChatMessage, me: String, context: ChatThreadContext) {
    val own = message.author == me
    Column(
        Modifier.fillMaxWidth(),
        horizontalAlignment = if (own) Alignment.End else Alignment.Start,
    ) {
        if (changeable(message, me) || hasForwardAction(message)) {
            MessageMenu(message, context) { ChatBubble(message, own, it) }
        } else if (message.deleted) {
            ChatBubble(message, own, Modifier)
        } else {
            val menu = ReactionMenu(
                ReactionTarget(message.groupId, message.author, message.id),
                message.reactions,
                context.actions.onReact,
            )
            ReactionLongPress(menu, bubble = { ChatBubble(message, own, it) })
        }
        if (!message.deleted) {
            MessageReactions(message, context.actions.onReact)
        }
    }
}

internal data class ChatThreadContext(
    val form: ChatForm,
    val state: ChatState?,
    val actions: ChatActions,
)
