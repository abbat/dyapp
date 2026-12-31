package com.dyapp

import android.content.res.Configuration
import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.assertTextEquals
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.longClick
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performTouchInput
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Rule
import org.junit.Test
import uniffi.dyapp.ChatSubmission
import java.util.Locale

class GroupScreenTests {
    @get:Rule
    val compose = createComposeRule()

    @Test
    fun groupContentRendersMessagesEventsAndMentionsInEnglishAndRussian() {
        for (language in listOf("en", "ru")) {
            val base = InstrumentationRegistry.getInstrumentation().targetContext
            val configuration = Configuration(base.resources.configuration).apply {
                setLocale(Locale.forLanguageTag(language))
            }
            val context = base.createConfigurationContext(configuration)
            compose.setContent {
                LocalizedTestContext(context) {
                    GroupContent(testGroupSnapshot("Team"), onBack = {})
                }
            }
            val actor = "ab".repeat(32)
            compose.onNodeWithTag("group-history").assertIsDisplayed()
            compose.onNodeWithText("Team").assertIsDisplayed()
            compose.onNodeWithText("Description").assertIsDisplayed()
            compose.onNodeWithText("hello").assertIsDisplayed()
            compose.onNodeWithTag("group-event").assertTextEquals(
                "${shortPeerId(actor)} ${context.getString(R.string.groups_event_created)}",
            )
            compose.onNodeWithText(context.getString(R.string.groups_mentions)).assertIsDisplayed()
            compose.onNodeWithText(context.getString(R.string.groups_unread_mention)).assertIsDisplayed()
            compose.onAllNodesWithText(shortPeerId(actor)).assertCountEquals(3)
        }
    }

    @Test
    fun groupMessageUsesSharedReactionSubmission() {
        val snapshot = testGroupSnapshot("Team")
        val calls = mutableListOf<ReactionTarget>()
        val action: ReactionAction = { target, emoji, removed ->
            check(emoji == THUMBS_UP)
            check(!removed)
            calls += target
            Result.success(ChatSubmission.Accepted(ByteArray(16)))
        }
        compose.setContent {
            GroupContent(snapshot, onBack = {}, onReact = action)
        }
        compose.onNodeWithText("hello").performTouchInput { longClick() }
        compose.onNodeWithContentDescription("Add Thumbs up").performClick()
        compose.waitUntil(5_000) { calls.size == 1 }
        val target = calls.single()
        check(target.groupId.contentEquals(snapshot.group.groupId))
        check(target.id.contentEquals(snapshot.messages.single().id))
        check(target.author == "ab".repeat(32))
    }
}
