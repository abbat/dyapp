package com.dyapp

import android.content.ClipData
import android.content.ClipboardManager
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.assertTextEquals
import androidx.compose.ui.test.hasTestTag
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.isEnabled
import androidx.compose.ui.test.junit4.v2.createAndroidComposeRule
import androidx.compose.ui.test.onAllNodesWithTag
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performImeAction
import androidx.compose.ui.test.performScrollTo
import androidx.compose.ui.test.performSemanticsAction
import androidx.compose.ui.test.performTextReplacement
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.rules.RuleChain
import uniffi.dyapp.profileInterestLimits

class ProfileInterestUiTests {
    val compose = createAndroidComposeRule<MainActivity>()

    @get:Rule
    val rules: RuleChain = RuleChain.outerRule(lockChoice(skipped = true)).around(compose)

    private fun replace(typed: String) {
        compose.onNodeWithTag("profile-interests").performScrollTo().performTextReplacement(typed)
    }

    private fun paste(text: String) {
        val field = compose.onNodeWithTag("profile-interests").performScrollTo()
        field.performClick()
        compose.runOnIdle {
            val clipboard = compose.activity.getSystemService(ClipboardManager::class.java)
            clipboard.setPrimaryClip(ClipData.newPlainText("Interests", text))
        }
        field.performSemanticsAction(SemanticsActions.PasteText) { action ->
            check(action()) { "Interest field refused the clipboard action" }
        }
    }

    private fun assertInput(expected: String) {
        val actual = compose.onNodeWithTag("profile-interests").performScrollTo()
            .fetchSemanticsNode()
            .config[SemanticsProperties.EditableText].text
        assertEquals(expected, actual)
    }

    private fun removeInterests() {
        val removeTag = "profile-interest-remove-0"
        repeat(profileInterestLimits().maxTags.toInt()) {
            if (compose.onAllNodesWithTag(removeTag).fetchSemanticsNodes().isEmpty()) return
            compose.onNodeWithTag(removeTag).performScrollTo().performClick()
        }
        compose.onNodeWithTag(removeTag).assertDoesNotExist()
    }

    private fun awaitInterest(index: Int, expected: String) {
        compose.awaitNode(hasTestTag("profile-interest-item-$index") and hasText(expected))
    }

    private fun reopen() {
        compose.onNodeWithTag("nav-search").performClick()
        compose.openProfileEditor()
    }

    @Test
    fun editedTagsReopenCanonicalAndSavingBlankClearsThem() {
        compose.skipNetworkEntry()
        compose.openProfileEditor()
        removeInterests()
        replace(" MUSIC ")
        compose.onNodeWithTag("profile-interests").performImeAction()
        awaitInterest(0, "music")
        paste("Tea, Coffee\nmusic")
        awaitInterest(1, "tea, coffee")
        awaitInterest(2, "music")
        compose.saveProfile()
        reopen()
        for ((index, item) in listOf("music", "tea, coffee", "music").withIndex()) {
            compose.onNodeWithTag("profile-interest-item-$index").assertTextEquals(item)
        }
        removeInterests()
        compose.saveProfile()
        reopen()
        compose.onNodeWithTag("profile-interest-item-0").assertDoesNotExist()
    }

    @Test
    fun overlongTagReportsValidationAndKeepsInputEditable() {
        compose.skipNetworkEntry()
        compose.openProfileEditor()
        removeInterests()
        val invalid = "x".repeat(profileInterestLimits().maxTagChars.toInt() + 1)
        replace(invalid)
        compose.onNodeWithTag("profile-interest-add").performScrollTo().performClick()
        compose.onNodeWithTag("profile-interest-item-0").assertDoesNotExist()
        assertInput(invalid)
        replace("recovered")
        assertInput("recovered")
        compose.awaitNode(hasTestTag("profile-interest-add") and isEnabled())
            .performScrollTo()
            .assertIsDisplayed()
            .performClick()
        compose.awaitNode(hasTestTag("profile-interest-item-0") and hasText("recovered"))
            .performScrollTo()
            .assertIsDisplayed()
        paste("valid\n$invalid")
        compose.onNodeWithTag("profile-interest-item-0").assertTextEquals("recovered")
        compose.onNodeWithTag("profile-interest-item-1").assertDoesNotExist()
        compose.saveProfile()
        compose.onNodeWithTag("profile-status").assertTextEquals(compose.activity.getString(R.string.profile_saved))
    }
}
