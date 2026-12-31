package com.dyapp

import androidx.compose.ui.test.hasAnyAncestor
import androidx.compose.ui.test.hasTestTag
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.junit4.v2.createAndroidComposeRule
import androidx.compose.ui.test.longClick
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performTextInput
import androidx.compose.ui.test.performTouchInput
import org.junit.Rule
import org.junit.Test
import org.junit.rules.RuleChain
import uniffi.dyapp.ChatMessage

/** Real UI-to-FFI reaction delivery, removal and restart coverage on the runner's node. */
class TwoPeerReactionTests {
    val compose = createAndroidComposeRule<MainActivity>()

    @get:Rule
    val rules: RuleChain = RuleChain.outerRule(lockChoice(skipped = true)).around(compose)

    @Test
    fun reactionsReachThePeerAndSurviveItsRestart() {
        compose.skipNetworkEntry()
        try {
            compose.activateLocalNode()
            compose.publishToReadback()
            val me = ownPeerId()
            TestPeer("reactions").use { peer ->
                val target = sendMatchedText(peer, me, "Reaction target")
                verifyReactionLifecycle(peer, target, me)
            }
        } finally {
            forgetNetworks()
        }
    }

    private fun sendMatchedText(peer: TestPeer, me: String, text: String): ChatMessage {
        peer.session.like(me, true)
        compose.matchFromLikedYou(peer)
        compose.onNodeWithTag("view-message-match").performClick()
        compose.awaitOpenChatSnapshot()
        compose.onNodeWithTag("chat-input").performTextInput(text)
        compose.onNodeWithTag("chat-send").performClick()
        compose.waitForThreadText(text)
        peer.awaitMessage(me, "the reaction target") { it.text == text }
        return peer.session.chatHistory(me).messages.single { it.author == me && it.text == text }
    }

    private fun verifyReactionLifecycle(peer: TestPeer, target: ChatMessage, me: String) {
        val text = checkNotNull(target.text)
        val aggregate = hasText("$THUMBS_UP 1") and hasAnyAncestor(hasTestTag("chat-thread"))
        press(text)
        compose.onNodeWithContentDescription("Add Thumbs up").performClick()
        peer.awaitReaction(target, THUMBS_UP, me, true)
        peer.restart()
        peer.awaitReaction(target, THUMBS_UP, me, true)
        compose.waitUntil(RECEIVE_WAIT_MS) { compose.shown(aggregate) }
        press(text)
        compose.onNodeWithContentDescription("Remove Thumbs up").performClick()
        peer.awaitReaction(target, THUMBS_UP, me, false)
        peer.restart()
        peer.awaitReaction(target, THUMBS_UP, me, false)
        compose.waitUntil(RECEIVE_WAIT_MS) { !compose.shown(aggregate) }
    }

    private fun press(text: String) =
        compose.onNode(hasText(text) and hasAnyAncestor(hasTestTag("chat-thread"))).performTouchInput { longClick() }
}
