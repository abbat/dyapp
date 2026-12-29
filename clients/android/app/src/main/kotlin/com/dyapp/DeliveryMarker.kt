package com.dyapp

import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import uniffi.dyapp.ChatDelivery
import uniffi.dyapp.ChatMessage

private enum class State(val tag: String, val glyph: String, val description: Int) {
    PENDING("pending", "\u25F7", R.string.chat_pending),
    NODE_ACCEPTED("nodeAccepted", "\u2713", R.string.chat_sent),
    DEVICE_RECEIVED("deviceReceived", "\u25A3\u2713", R.string.chat_delivered),
    READ("read", "\u2713\u2713", R.string.chat_read),
}

@Composable
internal fun DeliveryMarker(message: ChatMessage) {
    val delivery = message.delivery ?: return
    if (message.deleted) return
    val state = if (message.read && !message.edited) {
        State.READ
    } else {
        when (delivery) {
            ChatDelivery.PENDING -> State.PENDING
            ChatDelivery.NODE_ACCEPTED -> State.NODE_ACCEPTED
            ChatDelivery.DEVICE_RECEIVED -> State.DEVICE_RECEIVED
        }
    }
    val description = stringResource(state.description)
    Text(
        text = state.glyph,
        modifier = Modifier
            .testTag("chat-delivery-${state.tag}")
            .semantics { contentDescription = description },
        color = MaterialTheme.colorScheme.onSurfaceVariant,
        style = MaterialTheme.typography.titleSmall,
    )
}
