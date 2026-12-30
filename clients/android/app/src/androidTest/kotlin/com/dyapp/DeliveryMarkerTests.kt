package com.dyapp

import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.test.assertContentDescriptionEquals
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.unit.Density
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Rule
import org.junit.Test
import uniffi.dyapp.ChatDelivery
import uniffi.dyapp.ChatHistory
import uniffi.dyapp.ChatMessage
import uniffi.dyapp.ChatState

class DeliveryMarkerTests {
    @get:Rule
    val compose = createComposeRule()

    private fun string(id: Int) = InstrumentationRegistry.getInstrumentation().targetContext.getString(id)

    @Composable
    private fun Content(messages: List<ChatMessage>, scale: Float) {
        CompositionLocalProvider(LocalDensity provides Density(scale, scale)) {
            ChatContent(
                "peer-abcdef",
                "me",
                ChatHistory(ChatState.OPEN, messages, false),
                ChatForm(remember { mutableStateOf("") }),
                ChatActions({}, {}, {}, {}, {}),
            )
        }
    }

    private fun show(messages: List<ChatMessage>, scale: Float) = compose.setContent {
        Content(messages, scale)
    }

    @Test
    fun markersExposeDistinctSemanticsAtBothFontScales() {
        for (scale in listOf(1f, 2f)) {
            show(
                listOf(
                    message("me", "pending", ChatDelivery.PENDING),
                    message("me", "accepted", ChatDelivery.NODE_ACCEPTED),
                    message("me", "received", ChatDelivery.DEVICE_RECEIVED),
                    message("me", "read", ChatDelivery.DEVICE_RECEIVED).copy(read = true),
                ),
                scale,
            )
            for ((state, description) in listOf(
                "pending" to R.string.chat_pending,
                "nodeAccepted" to R.string.chat_sent,
                "deviceReceived" to R.string.chat_delivered,
                "read" to R.string.chat_read,
            )) {
                compose.onNodeWithTag("chat-delivery-$state").assertContentDescriptionEquals(string(description))
            }
        }
    }

    @Test
    fun deliveryUpdatesReplaceMarkerSemantics() {
        val current = mutableStateOf(message("me", "update", ChatDelivery.PENDING))
        compose.setContent { Content(listOf(current.value), 1f) }
        compose.onNodeWithTag("chat-delivery-pending").assertExists()
        compose.runOnIdle { current.value = current.value.copy(delivery = ChatDelivery.NODE_ACCEPTED) }
        compose.onNodeWithTag("chat-delivery-pending").assertDoesNotExist()
        compose.onNodeWithTag("chat-delivery-nodeAccepted").assertExists()
        compose.runOnIdle { current.value = current.value.copy(delivery = ChatDelivery.DEVICE_RECEIVED) }
        compose.onNodeWithTag("chat-delivery-nodeAccepted").assertDoesNotExist()
        compose.onNodeWithTag("chat-delivery-deviceReceived").assertExists()
        compose.runOnIdle { current.value = current.value.copy(read = true) }
        compose.onNodeWithTag("chat-delivery-deviceReceived").assertDoesNotExist()
        compose.onNodeWithTag("chat-delivery-read").assertExists()
    }

    @Test
    fun onlyOwnUneditedMessagesClaimRead() {
        show(
            listOf(
                message("me", "edited", ChatDelivery.DEVICE_RECEIVED).copy(read = true, edited = true),
                message("me", "deleted", ChatDelivery.DEVICE_RECEIVED).copy(read = true, deleted = true),
                message("peer-abcdef", "incoming", ChatDelivery.DEVICE_RECEIVED).copy(read = true),
            ),
            1f,
        )
        compose.onNodeWithTag("chat-delivery-read").assertDoesNotExist()
    }
}
