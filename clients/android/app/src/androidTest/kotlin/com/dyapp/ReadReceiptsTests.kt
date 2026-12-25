package com.dyapp

import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.state.ToggleableState
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.hasAnyAncestor
import androidx.compose.ui.test.hasTestTag
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.isEnabled
import androidx.compose.ui.test.junit4.v2.createAndroidComposeRule
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
import androidx.compose.ui.test.performSemanticsAction
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Rule
import org.junit.Test
import org.junit.rules.RuleChain

class ReadReceiptsTests {
    val compose = createAndroidComposeRule<MainActivity>()

    @get:Rule
    val rules: RuleChain = RuleChain.outerRule(lockChoice(skipped = true)).around(compose)

    private val slots = RustBridge.slots(InstrumentationRegistry.getInstrumentation().targetContext)

    private fun stored() = RustBridge.withChats(slots.open() as Opened.Ready) { it.readReceipts() }

    private fun ready(on: Boolean) = compose.awaitNode(
        hasTestTag("send-read-receipts") and isEnabled() and
            SemanticsMatcher.expectValue(
                SemanticsProperties.ToggleableState,
                if (on) ToggleableState.On else ToggleableState.Off
            )
    )

    private fun changeTo(on: Boolean) {
        ready(!on).performScrollTo().performSemanticsAction(SemanticsActions.OnClick)
        ready(on)
    }

    @Test
    fun theReadReceiptSwitchIsOffByDefaultAndStored() {
        compose.shownPeerId()
        compose.openSettingsPane("settings-privacy")
        changeTo(true)
        check(stored()) { "On was not stored" }
        compose.activityRule.scenario.recreate()
        compose.skipNetworkEntry()
        compose.openSettingsPane("settings-privacy")
        changeTo(false)
        check(!stored()) { "Off was not stored" }
        compose.onNodeWithTag("receipts-error").assertDoesNotExist()
    }

    @Test
    fun readReceiptsAreOffByDefaultAndSentWhenTheChatIsShown() {
        compose.skipNetworkEntry()
        try {
            compose.activateLocalNode()
            compose.publishToReadback()
            val me = ownPeerId()
            TestPeer("read-receipts").use { peer ->
                peer.session.like(me, true)
                compose.matchFromLikedYou(peer)
                compose.onNodeWithTag("view-message-match").performClick()
                compose.awaitOpenChatSnapshot()
                peer.session.sendText(me, "Read when shown")
                compose.waitForThreadText("Read when shown")
                check(!stored())
                val opened = slots.open() as Opened.Ready
                check(RustBridge.withChats(opened) { it.sendReads(peer.peerId) } == 0u)
                RustBridge.withChats(opened) { it.setReadReceipts(true) }
                compose.onNodeWithTag("chat-back").performClick()
                compose.awaitNode(hasTestTag("nav-chats")).performClick()
                val row = hasText(shortPeerId(peer.peerId)) and hasAnyAncestor(hasTestTag("chat-list"))
                compose.awaitNode(row).performClick()
                compose.awaitOpenChatSnapshot()
                compose.waitForThreadText("Read when shown")
                peer.awaitRead(me, "Read when shown")
            }
        } finally {
            forgetNetworks()
        }
    }
}
