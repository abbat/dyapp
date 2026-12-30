package com.dyapp

import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.assertTextEquals
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Rule
import org.junit.Test
import uniffi.dyapp.ChatHistory
import uniffi.dyapp.ChatItem
import uniffi.dyapp.ChatMessage
import uniffi.dyapp.ChatState
import java.text.DateFormat
import java.time.Instant
import java.util.Date

class ChatGroupingTests {
    @get:Rule
    val compose = createComposeRule()

    private val timestamp = Instant.parse("2026-01-01T12:00:00Z").toEpochMilli().toULong()

    private fun show(messages: List<ChatMessage>) = compose.setContent {
        ChatContent(
            "peer-abcdef",
            "me",
            ChatHistory(ChatState.OPEN, messages, false),
            ChatForm(remember { mutableStateOf("") }),
            ChatActions({}, {}, {}, {}, {}),
        )
    }

    @Test
    fun timedMessagesShareOneGroupAndUseCompactTime() {
        val messages = (1..2).map {
            message("me", "message-$it").copy(id = byteArrayOf(it.toByte()), sentAtMs = timestamp)
        }
        show(messages)
        val context = InstrumentationRegistry.getInstrumentation().targetContext
        val locale = context.resources.configuration.locales[0]
        val date = Date(timestamp.toLong())
        val clock = DateFormat.getTimeInstance(DateFormat.SHORT, locale).format(date)
        val day = DateFormat.getDateInstance(DateFormat.MEDIUM, locale).format(date)
        val full = DateFormat.getDateTimeInstance(DateFormat.SHORT, DateFormat.SHORT, locale).format(date)
        val items = messages.map { ChatItem.Text(it) }
        val group = chatPresentationRows(items).filterIsInstance<ChatRow.Message>().first().groupKey
        compose.onAllNodes(SemanticsMatcher.expectValue(chatMessageGroupKey, group)).assertCountEquals(2)
        compose.onAllNodesWithText(clock).assertCountEquals(2)
        compose.onNodeWithTag("chat-day-separator").assertTextEquals(day)
        compose.onNodeWithText(full).assertDoesNotExist()
    }

    @Test
    fun latestMessageInLongGroupScrollsIntoView() {
        val messages = (1..60).map {
            message("me", "message-$it").copy(id = byteArrayOf(it.toByte()), sentAtMs = timestamp)
        }
        show(messages)
        compose.onNodeWithText("message-60").assertIsDisplayed()
    }
}
