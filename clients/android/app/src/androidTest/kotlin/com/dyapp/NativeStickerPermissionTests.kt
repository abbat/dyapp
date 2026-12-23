package com.dyapp

import androidx.compose.ui.test.hasTestTag
import androidx.compose.ui.test.isEnabled
import androidx.compose.ui.test.junit4.v2.createAndroidComposeRule
import androidx.compose.ui.test.performClick
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Rule
import org.junit.Test
import org.junit.rules.RuleChain

class NativeStickerPermissionTests {
    private val compose = createAndroidComposeRule<MainActivity>()

    @get:Rule
    val rules: RuleChain = RuleChain.outerRule(lockChoice(skipped = true)).around(compose)

    @Test
    fun forgettingSharedPacksRefusesOnlyTheSelectedContactsLateRequest() {
        compose.skipNetworkEntry()
        try {
            compose.activateLocalNode()
            compose.publishToReadback()
            val context = InstrumentationRegistry.getInstrumentation().targetContext
            val owner = RustBridge.slots(context).open() as Opened.Ready
            val fixture = StickerPermissionFixture(owner)
            TestPeer("sticker-permission-keep").use { kept ->
                TestPeer("sticker-permission-forget").use { forgotten ->
                    val keptSticker = fixture.share(kept, "Keep sticker permission")
                    val forgottenSticker = fixture.share(forgotten, "Forget sticker permission")
                    changePackPermission(kept, confirm = false)
                    fixture.requirePermission(kept, true)
                    changePackPermission(forgotten, confirm = true)
                    compose.waitUntil(30_000) { !fixture.hasPermission(forgotten) }
                    fixture.requirePermission(kept, true)
                    fixture.requestAndRequireAdmission(forgotten, forgottenSticker, allowed = false)
                    fixture.requestAndRequireAdmission(kept, keptSticker, allowed = true)
                }
            }
        } finally {
            forgetNetworks()
        }
    }

    private fun changePackPermission(peer: TestPeer, confirm: Boolean) {
        compose.activityRule.scenario.recreate()
        compose.openStickerConversation(peer)
        compose.awaitNode(hasTestTag("chat-more")).performClick()
        compose.awaitNode(hasTestTag("chat-forget-packs")).performClick()
        val action = if (confirm) "chat-forget-packs-confirm" else "chat-forget-packs-cancel"
        compose.awaitNode(hasTestTag(action) and isEnabled()).performClick()
        compose.waitUntil(30_000) { !compose.shown(hasTestTag(action)) }
        compose.awaitNode(hasTestTag("chat-back")).performClick()
        compose.awaitNode(hasTestTag("nav-chats"))
    }
}
