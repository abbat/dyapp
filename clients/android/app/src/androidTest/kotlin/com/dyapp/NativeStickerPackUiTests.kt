package com.dyapp

import androidx.compose.ui.semantics.SemanticsNode
import androidx.compose.ui.test.hasAnyAncestor
import androidx.compose.ui.test.hasTestTag
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.isEnabled
import androidx.compose.ui.test.junit4.v2.createAndroidComposeRule
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Assert.assertArrayEquals
import org.junit.Rule
import org.junit.Test
import org.junit.rules.RuleChain
import uniffi.dyapp.ChatItem
import java.net.InetSocketAddress
import java.net.Socket

class NativeStickerPackUiTests {
    private val compose = createAndroidComposeRule<MainActivity>()

    @get:Rule
    val rules: RuleChain = RuleChain.outerRule(lockChoice(skipped = true)).around(compose)

    @Test
    fun receivedPackCanBeSavedAndResentFromThePicker() {
        compose.skipNetworkEntry()
        try {
            compose.activateLocalNode()
            compose.publishToReadback()
            val instrumentation = InstrumentationRegistry.getInstrumentation()
            val owner = RustBridge.slots(instrumentation.targetContext).open() as Opened.Ready
            TestPeer("sticker-ui-sender").use { sender ->
                NativeForwardConversations(owner).establish(sender, "Sticker pack invitation")
                val archive = instrumentation.context.assets.open("sticker-pack.tar").use { it.readBytes() }
                val pack = sender.session.importStickerPack(archive)
                val frame = sender.session.savedStickerFrame(pack.packId, 0u)
                sender.session.submitSavedSticker(owner.peerId, pack.packId, 0u)
                awaitIncomingSticker(owner, sender)
                expireSticker(sender.peerId)
                openConversation(sender)
                requestPack(sender)
                resend(pack.packId)
                val received = awaitReply(sender, owner.peerId)
                assertArrayEquals(pack.packId, received.sticker.packId)
                assertArrayEquals(frame.sha256, received.sticker.sha256)
            }
        } finally {
            forgetNetworks()
        }
    }

    private fun awaitIncomingSticker(owner: Opened.Ready, sender: TestPeer) {
        PeerTransition("app receives the sticker envelope").await(
            ready = {
                RustBridge.withChats(owner) { chat ->
                    chat.chatItems(sender.peerId).any {
                        it is ChatItem.Sticker && it.sticker.author == sender.peerId
                    }
                }
            },
            advance = {
                sender.session.receive()
                RustBridge.withChats(owner) { it.receive() }
            }
        )
    }

    private fun expireSticker(sender: String) {
        Socket().use { socket ->
            socket.connect(InetSocketAddress("10.0.2.2", 33_448), 10_000)
            socket.soTimeout = 30_000
            val request = "POST /$sender HTTP/1.0\r\nHost: 10.0.2.2\r\nContent-Length: 0\r\n\r\n"
            socket.getOutputStream().write(request.toByteArray(Charsets.US_ASCII))
            val response = socket.getInputStream().bufferedReader(Charsets.US_ASCII).readLine()
            check(response?.split(' ')?.getOrNull(1) == "204") { "Sticker expiry failed: $response" }
        }
    }

    private fun openConversation(sender: TestPeer) {
        compose.activityRule.scenario.recreate()
        compose.awaitNode(hasTestTag("nav-chats")).performClick()
        val row = hasText(shortPeerId(sender.peerId)) and hasAnyAncestor(hasTestTag("chat-list"))
        compose.awaitNode(row).performScrollTo().performClick()
        compose.awaitOpenChatSnapshot()
    }

    private fun requestPack(sender: TestPeer) {
        val unavailable = compose.activity.getString(R.string.sticker_image_unavailable)
        val status = hasTestTag("chat-sticker-status") and hasText(unavailable)
        val manualLoad = hasTestTag("chat-sticker-load") and isEnabled()
        // The automatic read may finish before a manual action is available on screen.
        compose.awaitNode(manualLoad or status)
        val load = compose.onAllNodes(manualLoad).fetchSemanticsNodes().singleOrNull()
            ?.config
            ?.get(applicationClickKey)
        if (load != null) compose.runOnIdle { load() }
        compose.awaitNode(status)
        compose.onNodeWithTag("chat-sticker-image").assertDoesNotExist()
        val fallback = compose.activity.getString(
            R.string.chat_sticker_fallback,
            "\uD83D\uDE3A",
            "Android native cats"
        )
        compose.awaitNode(hasText(fallback))
        requestCurrentPack()
        val waiting = compose.activity.getString(R.string.sticker_pack_waiting, "Android native cats")
        compose.awaitNode(hasTestTag("sticker-pack-caption") and hasText(waiting))
        val saved = compose.activity.getString(R.string.sticker_pack_saved, "Android native cats")
        val caption = hasTestTag("sticker-pack-caption") and hasText(saved)
        PeerTransition("sticker pack saved by the app", RECEIVE_WAIT_MS).await(
            ready = { compose.shown(caption) },
            advance = { sender.session.receive() }
        )
    }

    private fun requestCurrentPack() {
        val request = hasTestTag("sticker-pack-REQUEST") and isEnabled()
        compose.waitUntil(CHECK_WAIT_MS) {
            val root = compose.onRoot().fetchSemanticsNode()
            // Refresh can replace the control. Read and activate it in the same UI turn.
            compose.runOnUiThread {
                val control = descendants(root).singleOrNull(request::matches)
                    ?: return@runOnUiThread false
                control.config[applicationClickKey]()
                true
            }
        }
    }

    private fun descendants(node: SemanticsNode): Sequence<SemanticsNode> =
        node.children.asSequence().flatMap { sequenceOf(it) + descendants(it) }

    private fun resend(pack: ByteArray) {
        val id = stickerPackIdText(pack)
        compose.awaitNode(hasTestTag("chat-stickers") and isEnabled()).performClick()
        clickEnabled("sticker-picker-pack-$id")
        clickEnabled("sticker-picker-choice-$id-0")
    }

    private fun clickEnabled(tag: String) {
        compose.awaitNode(hasTestTag(tag) and isEnabled()).performScrollTo().performClick()
    }

    private fun awaitReply(sender: TestPeer, owner: String): ChatItem.Sticker {
        fun received() = sender.session.chatItems(owner).filterIsInstance<ChatItem.Sticker>()
            .singleOrNull { it.sticker.author == owner }

        PeerTransition("saved sticker received by the original sender").await(
            ready = { received() != null },
            advance = { sender.session.receive() }
        )
        return checkNotNull(received())
    }
}
