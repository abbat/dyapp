package com.dyapp

import android.content.res.Configuration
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
}
