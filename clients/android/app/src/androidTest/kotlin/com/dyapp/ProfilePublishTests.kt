package com.dyapp

import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.test.assertIsEnabled
import androidx.compose.ui.test.assertIsNotEnabled
import androidx.compose.ui.test.assertIsOff
import androidx.compose.ui.test.assertIsOn
import androidx.compose.ui.test.assertTextContains
import androidx.compose.ui.test.assertTextEquals
import androidx.compose.ui.test.hasTestTag
import androidx.compose.ui.test.isDisplayed
import androidx.compose.ui.test.isEnabled
import androidx.compose.ui.test.junit4.ComposeTestRule
import androidx.compose.ui.test.junit4.v2.createAndroidComposeRule
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
import androidx.compose.ui.test.performSemanticsAction
import androidx.compose.ui.test.performTextClearance
import androidx.compose.ui.test.performTextInput
import androidx.compose.ui.test.performTextReplacement
import org.junit.Rule
import org.junit.Test
import org.junit.rules.RuleChain
import uniffi.dyapp.setTestProfilePowBits

private const val PUBLISH_WAIT_MS = 30_000L
internal const val READBACK_WAIT_MS = 120_000L

// The core's limit on a profile text field.
private const val PUBLIC_NAME_CHARS = 64

private fun ComposeTestRule.eligibility(id: Int) = waitForText("profile-publish-eligibility", id)

internal fun ComposeTestRule.openPublish() {
    // The no-network test runs the proof without ever activating the node.
    setTestProfilePowBits(4u)
    awaitNode(hasTestTag("profile-publish") and isEnabled())
        .performScrollTo()
        .performSemanticsAction(SemanticsActions.OnClick)
    awaitNode(hasTestTag("profile-public-fields"))
}

private fun ComposeTestRule.acceptConsent(tag: String) {
    // The preview can grow while loading in the scrolling dialog. Invoke the tagged row's action.
    awaitNode(hasTestTag(tag) and isEnabled()).assertIsOff()
        .performSemanticsAction(SemanticsActions.OnClick)
    onNodeWithTag(tag).assertIsOn()
}

internal fun ComposeTestRule.confirmBoth() {
    awaitNode(hasTestTag("profile-public-fields"))
    acceptConsent("profile-attested")
    eligibility(R.string.profile_confirm_public_required)
    onNodeWithTag("profile-publish-confirm").assertIsNotEnabled()
    acceptConsent("profile-disclosure")
    eligibility(R.string.profile_eligible)
    awaitNode(hasTestTag("profile-publish-confirm") and isEnabled())
}

// Enters a valid year whatever an earlier test saved, and publishes it through the local node.
internal fun ComposeTestRule.publishToReadback() {
    openProfileEditor()
    onNodeWithTag("birth-year").performScrollTo().performTextClearance()
    onNodeWithTag("birth-year").performTextInput("1990")
    saveProfile()
    openPublish()
    confirmBoth()
    onNodeWithTag("profile-publish-confirm").performClick()
    // The software emulator proves and publishes slowly.
    val shown = { tag: String -> onAllNodes(hasTestTag(tag)).fetchSemanticsNodes().isNotEmpty() }
    // A failed publish waits in the dialog, so stop there and say which step never ended.
    runCatching {
        waitUntil(READBACK_WAIT_MS) {
            val finished = !shown("profile-publish-confirm") && shown("profile-published-readback")
            finished || shown("profile-publish-error")
        }
    }.onFailure {
        val state = "publishing step: ${shown("profile-publish-status")}, " +
            "dialog: ${shown("profile-publish-confirm")}, proof: ${texts("profile-proof-progress")}"
        throw AssertionError("Stuck, $state", it)
    }
    check(!shown("profile-publish-error")) { "Publish failed: ${texts("profile-publish-error")}" }
}

private fun ComposeTestRule.expectOfflinePublicationRefusal(message: String) {
    onNodeWithTag("profile-publish-confirm").assertIsEnabled().performClick()
    waitUntil(PUBLISH_WAIT_MS) {
        onAllNodes(hasTestTag("profile-publish-error")).fetchSemanticsNodes().isNotEmpty()
    }
    onNodeWithTag("profile-publish-error").performScrollTo().assertTextEquals(message)
    onNodeWithTag("profile-disclosure").performScrollTo().assertIsOff()
}

private fun ComposeTestRule.cancelSavedPublication(refusal: String) {
    onNodeWithTag("profile-cancel").performClick()
    val pendingCancel = "profile-cancel-pending-publication"
    waitUntil(PUBLISH_WAIT_MS) {
        onAllNodes(hasTestTag(pendingCancel)).fetchSemanticsNodes().isNotEmpty()
    }
    onNodeWithTag(pendingCancel).performScrollTo().assertIsEnabled().performClick()
    waitUntil(PUBLISH_WAIT_MS) {
        onAllNodes(hasTestTag(pendingCancel)).fetchSemanticsNodes().isEmpty()
    }
    onNodeWithText(refusal).assertDoesNotExist()
}

private fun ComposeTestRule.cancelAndRepublish(previousReadback: String?) {
    // Off opens the publish dialog; cancelling it leaves the profile hidden.
    onNodeWithTag("profile-hidden").performSemanticsAction(SemanticsActions.OnClick)
    awaitNode(hasTestTag("profile-cancel")).performSemanticsAction(SemanticsActions.OnClick)
    waitUntil(PUBLISH_WAIT_MS) {
        onAllNodes(hasTestTag("profile-cancel")).fetchSemanticsNodes().isEmpty()
    }
    onNodeWithTag("profile-hidden").assertIsOn()
    check(texts("profile-published-readback").single() == previousReadback)

    onNodeWithTag("profile-hidden").performSemanticsAction(SemanticsActions.OnClick)
    confirmBoth()
    onNodeWithTag("profile-publish-confirm").performSemanticsAction(SemanticsActions.OnClick)
    waitUntil(READBACK_WAIT_MS) {
        val readback = texts("profile-published-readback").singleOrNull()
        val hidden = onAllNodes(hasTestTag("profile-hidden-notice")).fetchSemanticsNodes().isNotEmpty()
        readback != null && readback != previousReadback && !hidden
    }
    onNodeWithTag("profile-hidden").performScrollTo().assertIsOff()
}

class ProfilePublishTests {
    val compose = createAndroidComposeRule<MainActivity>()

    // Start past first-launch setup; LockSetupTests cover it.
    @get:Rule
    val rules: RuleChain = RuleChain.outerRule(lockChoice(skipped = true)).around(compose)

    private fun string(id: Int) = compose.activity.getString(id)

    private fun hiddenNotices() = compose.onAllNodes(hasTestTag("profile-hidden-notice")).fetchSemanticsNodes()

    // Closing the dialog drops its confirmations.
    private fun cancelDropsConfirmations() {
        compose.openPublish()
        compose.onNodeWithTag("profile-publish-confirm").assertIsNotEnabled()
        compose.confirmBoth()
        compose.onNodeWithTag("profile-cancel").performClick()
        compose.openPublish()
        compose.onNodeWithTag("profile-attested").performScrollTo().assertIsOff()
        compose.onNodeWithTag("profile-cancel").performClick()
    }

    private fun unsavedEditBlocksPublishing() {
        // Saving an empty year first makes the next input an edit whatever an earlier test saved.
        compose.onNodeWithTag("birth-year").performScrollTo().performTextClearance()
        compose.saveProfile()

        compose.onNodeWithTag("birth-year").performScrollTo().performTextInput("2000")
        compose.eligibility(R.string.profile_save_changes_before_publish)
        compose.onNodeWithTag("profile-publish").performScrollTo().assertIsNotEnabled()
        compose.saveProfile()
        compose.onNodeWithTag("profile-publish").performScrollTo().assertIsEnabled()
    }

    private fun saveName(name: String, status: Int) {
        compose.onNodeWithTag("profile-name").performScrollTo().performTextReplacement(name)
        compose.saveProfile()
        compose.onNodeWithTag("profile-status").assertTextEquals(string(status))
    }

    @Test
    fun aPublicNameIsTrimmedOnSaveAndARefusedOneSaysWhy() {
        compose.skipNetworkEntry()
        compose.openProfileEditor()
        saveName("x".repeat(PUBLIC_NAME_CHARS + 1), R.string.profile_name_invalid)
        saveName("  Anna  ", R.string.profile_saved)
        compose.openPublish()
        val row = compose.activity.getString(R.string.profile_preview_row, string(R.string.profile_name_row), "Anna")
        compose.onNodeWithTag("preview-name").performScrollTo().assertTextEquals(row)
        compose.onNodeWithTag("profile-cancel").performClick()
        // Later tests start without a public name.
        saveName("", R.string.profile_saved)
    }

    private fun saveHeight(height: String, status: Int) {
        compose.onNodeWithTag("profile-height").performScrollTo().performTextReplacement(height)
        compose.saveProfile()
        compose.onNodeWithTag("profile-status").assertTextEquals(string(status))
        compose.onNodeWithTag("profile-height").performScrollTo().assertTextContains(height, substring = false)
        if (status != R.string.profile_saved) {
            compose.onNodeWithTag("profile-publish").performScrollTo().assertIsNotEnabled()
        }
    }

    @Test
    fun aHeightIsShownClearedAndARefusedOneSaysWhy() {
        compose.skipNetworkEntry()
        compose.openProfileEditor()
        saveHeight("49", R.string.profile_height_invalid)
        saveHeight("tall", R.string.profile_height_invalid)
        saveHeight("180", R.string.profile_saved)
        compose.openPublish()
        val row = compose.activity.getString(R.string.profile_preview_row, string(R.string.profile_height), "180")
        compose.onNodeWithText(row).performScrollTo().assertExists()
        compose.onNodeWithTag("profile-cancel").performClick()
        // Later tests start without a height.
        saveHeight("", R.string.profile_saved)
    }

    private fun saveAbout(about: String, status: Int) {
        compose.onNodeWithTag("profile-about").performScrollTo().performTextReplacement(about)
        // A touch can miss: the keyboard raised by the field may still be moving the form.
        compose.saveProfile()
        compose.onNodeWithTag("profile-status").assertTextEquals(string(status))
        compose.onNodeWithTag("profile-about").performScrollTo().assertTextContains(about, substring = false)
        if (status != R.string.profile_saved) {
            compose.onNodeWithTag("profile-publish").performScrollTo().assertIsNotEnabled()
        }
    }

    @Test
    fun aboutIsShownAsPlainTextClearedAndARefusedOneSaysWhy() {
        compose.skipNetworkEntry()
        compose.openProfileEditor()
        saveAbout("x".repeat(501), R.string.profile_about_invalid)
        saveAbout("An${Char(0x202E)}na", R.string.profile_about_invalid)
        val about = "First line\n<b>not bold</b>"
        saveAbout(about, R.string.profile_saved)
        compose.openPublish()
        val row = compose.activity.getString(R.string.profile_preview_row, string(R.string.profile_about), about)
        compose.onNodeWithTag("preview-about").performScrollTo().assertTextEquals(row)
        compose.onNodeWithTag("profile-cancel").performClick()
        // Later tests start without about.
        saveAbout("", R.string.profile_saved)
    }

    @Test
    fun publishNeedsFreshConfirmationsAndReportsNoNetwork() {
        compose.skipNetworkEntry()
        compose.openProfileEditor()
        cancelDropsConfirmations()
        unsavedEditBlocksPublishing()
        compose.openPublish()
        compose.onNodeWithTag("profile-attested").performScrollTo().assertIsOff()
        compose.confirmBoth()

        // Skipped network entry leaves no active network: the proof runs, publication fails and retries.
        compose.expectOfflinePublicationRefusal(string(R.string.profile_publish_error_not_connected))
        compose.onNodeWithText(string(R.string.profile_retry_publish)).assertExists()
        compose.onNodeWithTag("profile-publish-confirm").assertIsNotEnabled()

        compose.confirmBoth()
        compose.expectOfflinePublicationRefusal(string(R.string.profile_publish_error_not_connected))
        compose.cancelSavedPublication(string(R.string.profile_cancel_pending_publication_failed))
    }

    @Test
    fun publishThroughTheLocalNodeShowsTheSignedReadback() {
        compose.skipNetworkEntry()
        try {
            compose.activateLocalNode()
            compose.publishToReadback()
            compose.onNodeWithTag("profile-publish-error").assertDoesNotExist()
            compose.hideActivityIme(compose.activity)
            val readback = compose.onNodeWithTag("profile-published-readback")
            compose.waitUntil(
                conditionDescription = "the signed readback is visible in the profile editor",
                timeoutMillis = PUBLISH_WAIT_MS,
            ) {
                readback.performScrollTo()
                readback.isDisplayed()
            }
            compose.onNodeWithTag("profile-publish-confirm").assertDoesNotExist()
            compose.openPublish()
            compose.onNodeWithTag("profile-attested").performScrollTo().assertIsOff()
        } finally {
            forgetNetworks()
        }
    }

    @Test
    fun theSwitchHidesAndOnlyAPublicationShowsAgain() {
        compose.skipNetworkEntry()
        try {
            compose.activateLocalNode()
            compose.publishToReadback()
            val previousReadback = compose.texts("profile-published-readback").single()
            compose.onNodeWithTag("profile-hidden").performScrollTo().assertIsEnabled().assertIsOff().performClick()
            compose.waitUntil(READBACK_WAIT_MS) { hiddenNotices().isNotEmpty() }
            compose.onNodeWithTag("profile-hidden").performScrollTo().assertIsOn()

            compose.cancelAndRepublish(previousReadback)
        } finally {
            forgetNetworks()
        }
    }
}
