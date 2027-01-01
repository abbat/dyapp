package com.dyapp

import androidx.compose.foundation.layout.Column
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.longClick
import androidx.compose.ui.test.onAllNodesWithContentDescription
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.dp
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Rule
import org.junit.Test
import uniffi.dyapp.ChatMessage
import uniffi.dyapp.ChatSubmission
import uniffi.dyapp.ReactionView

class MessageReactionsTests {
    @get:Rule
    val compose = createComposeRule()
    private val context = InstrumentationRegistry.getInstrumentation().targetContext

    private val owner = "ab".repeat(32)
    private val peer = "cd".repeat(32)
    private val base = ChatMessage(
        groupId = ByteArray(16) { 7 },
        author = owner,
        id = ByteArray(16) { 9 },
        text = "hello",
        edited = false,
        deleted = false,
        unread = false,
        forwarded = false,
        delivery = null,
        read = false,
        sentAtMs = null,
        reactions = listOf(
            ReactionView(
                messageId = ByteArray(16) { 9 },
                emoji = THUMBS_UP,
                count = 1uL,
                mine = false,
                reactors = listOf(peer),
                unread = true,
                pending = false,
            )
        ),
    )
    private val calls = mutableListOf<Triple<String, String, Boolean>>()

    private fun actions(onReact: ReactionAction) = ChatActions(
        onReact = onReact,
        onSend = {},
        onProfile = {},
        onBack = {},
        onClear = {},
        onBlock = {},
    )

    @Composable
    private fun ReactionContent(message: ChatMessage, action: ChatActions) {
        Column {
            val menu = ReactionMenu(
                ReactionTarget(message.groupId, message.author, message.id),
                message.reactions,
                action.onReact,
            )
            ReactionLongPress(menu, bubble = { Text("hello", it) })
            MessageReactions(message, action.onReact)
        }
    }

    @Test
    fun exactAddRemoveAndDisclosureWork() {
        var message by mutableStateOf(base)
        val action = actions { target, _, removed ->
            calls += Triple(target.groupId.toString(), target.author, removed)
            message = message.copy(
                reactions = message.reactions.map {
                    it.copy(count = 2uL, mine = true, reactors = listOf(owner, peer), unread = false)
                }
            )
            Result.success(ChatSubmission.Accepted(ByteArray(16)))
        }
        compose.setContent { ReactionContent(message, action) }
        compose.onNodeWithText("$THUMBS_UP 1").performClick()
        compose.onNodeWithText("cdcdcd", substring = true).assertIsDisplayed()
        compose.onNodeWithText("hello").performTouchInput { longClick() }
        compose.onNodeWithContentDescription("Add Thumbs up").apply {
            val node = fetchSemanticsNode()
            assert(node.boundsInRoot.height >= with(node.layoutInfo.density) { 48.dp.toPx() })
        }.performClick()
        compose.waitUntil(5_000) { calls.size == 1 }
        compose.waitUntil(5_000) {
            compose.onAllNodesWithContentDescription("Add Thumbs up").fetchSemanticsNodes().isEmpty()
        }
        compose.onNodeWithContentDescription("Reactions").performClick()
        compose.onNodeWithContentDescription("Remove Thumbs up").performClick()
        compose.waitUntil(5_000) { calls.size == 2 }
        assert(calls.map { it.third } == listOf(false, true))
        assert(calls.all { it.second == owner })
    }

    @Test
    fun failureIsLocalizedAndVisible() {
        compose.setContent {
            MessageReactions(
                base,
                actions { _, _, _ -> Result.failure(Exception("offline")) }.onReact,
            )
        }
        compose.onNodeWithContentDescription("Reactions").performClick()
        compose.onNodeWithContentDescription("Add Thumbs up").performClick()
        val failure = context.getString(R.string.reaction_failed)
        compose.waitUntil(5_000) {
            compose.onAllNodesWithText(failure).fetchSemanticsNodes().isNotEmpty()
        }
        compose.onNodeWithText(failure).assertIsDisplayed()
    }

    @Test
    fun largeTextKeepsPickerUsable() {
        compose.setContent {
            CompositionLocalProvider(LocalDensity provides Density(1f, 2f)) {
                MessageReactions(
                    base,
                    actions { _, _, _ -> Result.success(ChatSubmission.Accepted(ByteArray(16))) }.onReact,
                )
            }
        }
        compose.onNodeWithContentDescription("Reactions").performClick()
        compose.onNodeWithContentDescription("Add Thumbs up").apply {
            val node = fetchSemanticsNode()
            assert(node.boundsInRoot.height >= with(node.layoutInfo.density) { 48.dp.toPx() })
        }
    }
}
