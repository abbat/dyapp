package com.dyapp

import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.test.ComposeTimeoutException
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.hasAnyAncestor
import androidx.compose.ui.test.hasTestTag
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.isEnabled
import androidx.compose.ui.test.junit4.v2.createAndroidComposeRule
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
import androidx.compose.ui.test.performTextInput
import androidx.compose.ui.test.printToString
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.rules.RuleChain
import uniffi.dyapp.IdentityKey

class ContactVerificationJourneyTests {
    val compose = createAndroidComposeRule<MainActivity>()

    @get:Rule
    val rules: RuleChain = RuleChain.outerRule(lockChoice(skipped = true)).around(compose)

    @Test
    fun verifyUnverifyAndAcknowledgeARealDeviceChange() {
        NativeMailDiagnostics.enable()
        compose.skipNetworkEntry()
        try {
            compose.activateLocalNode()
            compose.publishToReadback()
            val owner = RustBridge.slots(compose.activity).open() as Opened.Ready
            TestPeer("contact-verification").use { peer ->
                val preview = openConversation(owner, peer)

                openContactSafety()
                awaitSafetyStatus(R.string.safety_unverified)
                confirmSafety()
                assertVerifiedConversation(preview)
                openContactSafety(R.string.safety_verified)
                applySafetyAction(R.string.safety_remove)
                awaitSafetyStatus(R.string.safety_unverified)
                assertSafetyState(owner, peer, verified = false, newDevice = false)
                confirmSafety()
                assertSafetyState(owner, peer, verified = true, newDevice = false)
                observeDeviceChange(owner, peer)
            }
        } finally {
            forgetNetworks()
        }
    }

    private fun openConversation(owner: Opened.Ready, peer: TestPeer): String {
        peer.session.like(owner.peerId, true)
        compose.matchFromLikedYou(peer)
        compose.onNodeWithTag("view-message-match").performClick()
        compose.awaitOpenChatSnapshot()
        val preview = "Contact check ${peer.peerId}"
        compose.onNodeWithTag("chat-input").performTextInput(preview)
        compose.onNodeWithTag("chat-send").performClick()
        peer.awaitMessage(owner.peerId, "the contact check") { it.text == preview }
        compose.hideActivityIme(compose.activity)
        return preview
    }

    private fun assertVerifiedConversation(preview: String) {
        closeContactSafety()
        awaitContactMark("chat-profile", R.string.safety_verified)
        compose.onNodeWithTag("chat-back").performClick()

        val row = compose.awaitNode(hasText(preview) and hasAnyAncestor(hasTestTag("chat-list")))
        val rowTag = row.fetchSemanticsNode().config[SemanticsProperties.TestTag]
        row.performScrollTo()
        awaitContactMark(rowTag, R.string.safety_verified)
        row.performClick()
    }

    private fun openContactSafety(expectedMark: Int? = null) {
        compose.awaitNode(hasTestTag("chat-profile")).performClick()
        // Likes and safety marks insert content above the safety action asynchronously.
        compose.awaitNode(hasTestTag("view-match"))
        if (expectedMark != null) {
            val mark = hasTestTag("contact-safety-mark") and
                hasText(compose.activity.getString(expectedMark)) and
                hasAnyAncestor(hasTestTag("profile-view"))
            compose.awaitNode(mark)
        }
        compose.awaitNode(hasTestTag("view-safety") and isEnabled())
            .performScrollTo()
            .assertIsDisplayed()
            .performClick()
        assertSafetySemantics("the contact safety screen") {
            compose.awaitNode(hasTestTag("contact-safety")).assertIsDisplayed()
        }
    }

    private fun closeContactSafety() {
        compose.awaitNode(hasTestTag("safety-back")).performScrollTo().assertIsDisplayed().performClick()
        compose.awaitNode(hasTestTag("view-back")).assertIsDisplayed().performClick()
    }

    private fun confirmSafety() {
        applySafetyAction(R.string.safety_confirm)
        compose.awaitNode(hasTestTag("safety-confirm-dialog")).assertIsDisplayed()
        compose.awaitNode(hasTestTag("safety-confirm-confirm") and isEnabled())
            .assertIsDisplayed()
            .performClick()
        awaitSafetyStatus(R.string.safety_verified)
    }

    private fun awaitSafetyStatus(label: Int) {
        val expected = compose.activity.getString(label)
        assertSafetySemantics(expected) {
            compose.awaitNode(hasTestTag("safety-status") and hasText(expected))
                .performScrollTo()
                .assertIsDisplayed()
        }
    }

    private fun assertSafetySemantics(expected: String, assertion: () -> Unit) {
        try {
            assertion()
        } catch (failure: ComposeTimeoutException) {
            val state = runCatching { compose.onRoot().printToString().take(4_096) }.getOrNull()
            throw AssertionError("Contact safety did not show $expected. Visible semantics:\n$state", failure)
        }
    }

    private fun applySafetyAction(label: Int) {
        compose.awaitNode(hasTestTag("safety-apply") and hasText(compose.activity.getString(label)) and isEnabled())
            .performScrollTo()
            .assertIsDisplayed()
            .performClick()
    }

    private fun awaitContactMark(parent: String, label: Int) {
        val mark = hasTestTag("contact-safety-mark") and hasAnyAncestor(hasTestTag(parent))
        val expected = mark and hasText(compose.activity.getString(label))
        compose.waitUntil(RECEIVE_WAIT_MS) {
            compose.onAllNodes(expected, useUnmergedTree = true).fetchSemanticsNodes().isNotEmpty()
        }
        compose.onNode(expected, useUnmergedTree = true).assertIsDisplayed()
    }

    private fun observeDeviceChange(owner: Opened.Ready, peer: TestPeer) {
        // A real newer profile reaches the owner's cache through the chat's normal profile fetch.
        IdentityKey.generate().use { peer.session.publishAddedDeviceForUi(it) }
        closeContactSafety()
        awaitContactMark("chat-profile", R.string.safety_new_device)
        assertSafetyState(owner, peer, verified = false, newDevice = true)

        openContactSafety(R.string.safety_new_device)
        compose.awaitNode(hasTestTag("safety-new-device")).performScrollTo().assertIsDisplayed()
        applySafetyAction(R.string.safety_acknowledge)
        awaitSafetyStatus(R.string.safety_unverified)
        closeContactSafety()
        openContactSafety()
        awaitSafetyStatus(R.string.safety_unverified)
        compose.onNodeWithTag("safety-new-device").assertDoesNotExist()
        assertSafetyState(owner, peer, verified = false, newDevice = false)
    }

    private fun assertSafetyState(owner: Opened.Ready, peer: TestPeer, verified: Boolean, newDevice: Boolean) {
        val state = RustBridge.withChats(owner) { it.contactVerification(peer.peerId) }
        assertEquals(verified, state.verified)
        assertEquals(newDevice, state.newDevice)
    }
}
