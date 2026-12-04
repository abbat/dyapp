package com.dyapp

import androidx.compose.ui.test.assertTextEquals
import androidx.compose.ui.test.hasTestTag
import androidx.compose.ui.test.isEnabled
import androidx.compose.ui.test.junit4.v2.createAndroidComposeRule
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Rule
import org.junit.Test
import org.junit.rules.RuleChain

class NativeReceivedViewsUiTests {
    private val compose = createAndroidComposeRule<MainActivity>()

    @get:Rule
    val rules: RuleChain = RuleChain.outerRule(lockChoice(skipped = true)).around(compose)

    @Test
    fun incomingViewOpensTheExactPeerWhileSendingIsDisabled() {
        compose.skipNetworkEntry()
        try {
            compose.activateLocalNode()
            compose.publishToReadback()
            val context = InstrumentationRegistry.getInstrumentation().targetContext
            val owner = RustBridge.slots(context).open() as Opened.Ready
            TestPeer("received-view-ui").use { sender ->
                deliverView(owner, sender)
                compose.openSettingsPane("settings-privacy", "settings-views")
                compose.awaitNode(hasTestTag("received-view-open-1") and isEnabled())
                    .performScrollTo()
                    .performClick()
                compose.awaitNode(hasTestTag("view-peer"))
                    .assertTextEquals(compose.activity.getString(R.string.search_peer, sender.peerId))
                compose.awaitNode(hasTestTag("view-fields"))
                assertFalse(RustBridge.withChats(owner) { it.profileViewsEnabled() })
            }
        } finally {
            forgetNetworks()
        }
    }

    private fun deliverView(owner: Opened.Ready, sender: TestPeer) {
        assertFalse(RustBridge.withChats(owner) { it.profileViewsEnabled() })
        sender.session.setProfileViewsEnabled(true)
        sender.session.profileViewOpening(owner.peerId).use { opening ->
            assertNotNull(sender.session.submitProfileView(opening))
        }
        PeerTransition("profile view from the independent sender").await(
            ready = {
                RustBridge.withChats(owner) {
                    it.receivedProfileViews().singleOrNull()?.peerId == sender.peerId
                }
            },
            advance = {
                sender.session.receive()
                RustBridge.withChats(owner) { it.receive() }
            }
        )
    }
}
