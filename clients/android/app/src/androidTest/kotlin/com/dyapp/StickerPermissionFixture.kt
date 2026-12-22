package com.dyapp

import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import uniffi.dyapp.AndroidTestStickerEnvelope
import uniffi.dyapp.ChatItem
import uniffi.dyapp.ChatState
import uniffi.dyapp.ChatSticker
import uniffi.dyapp.ChatSubmission
import uniffi.dyapp.StickerPackSaveAction
import uniffi.dyapp.StickerPackSaveAttempt
import uniffi.dyapp.StickerPackSaveState
import uniffi.dyapp.androidTestStickerPair
import uniffi.dyapp.androidTestStickerPending
import uniffi.dyapp.androidTestStickerReceived
import java.io.File

/** A real app owner and two test contacts. The test only reads the isolated client databases. */
internal class StickerPermissionFixture(private val owner: Opened.Ready) {
    private val ownerDatabase = File(owner.slot.dir, "client.db").absolutePath
    private val packId = RustBridge.withChats(owner) { chat ->
        val assets = InstrumentationRegistry.getInstrumentation().context.assets
        val archive = assets.open("sticker-pack.tar").use { it.readBytes() }
        chat.importStickerPack(archive).packId
    }

    fun share(peer: TestPeer, invitation: String): ChatSticker {
        NativeForwardConversations(owner).establish(peer, invitation)
        val sent = RustBridge.withChats(owner) { it.submitSavedSticker(peer.peerId, packId, 0u) }
        check(sent is ChatSubmission.Accepted) { "Shared sticker was not accepted by the fixture node" }
        var received: ChatSticker? = null
        PeerTransition("contact receives the shared sticker", RECEIVE_WAIT_MS).await(
            ready = {
                val items = peer.session.chatItems(owner.peerId).filterIsInstance<ChatItem.Sticker>()
                received = items.singleOrNull { it.sticker.id.contentEquals(sent.id) }?.sticker
                received != null
            },
            advance = { peer.session.receive() }
        )
        val sticker = checkNotNull(received)
        assertEquals(owner.peerId, sticker.author)
        assertArrayEquals(packId, sticker.packId)
        requirePermission(peer, true)
        return sticker
    }

    fun requirePermission(peer: TestPeer, allowed: Boolean) {
        assertEquals("Permission for contact and shared pack", allowed, hasPermission(peer))
    }

    fun requestAndRequireAdmission(peer: TestPeer, sticker: ChatSticker, allowed: Boolean) {
        requirePermission(peer, allowed)
        assertEquals(ChatState.OPEN, peer.session.state(owner.peerId))
        assertEquals(ChatState.OPEN, RustBridge.withChats(owner) { it.state(peer.peerId) })
        assertFalse(hasResponse(peer))
        val before = pendingWrites(peer)
        val request = peer.session.changeStickerPackRequest(
            owner.peerId,
            sticker.groupId,
            sticker.author,
            sticker.id,
            StickerPackSaveAction.Request
        )
        check(request is StickerPackSaveAttempt.Ready) { "Request status unavailable: $request" }
        assertEquals(StickerPackSaveState.WAITING, request.status.state)
        val write = (pendingWrites(peer) - before).single()
        PeerTransition("owner applies the exact late request", RECEIVE_WAIT_MS).await(
            ready = { authenticatedReceipt(write) },
            advance = {
                peer.session.receive()
                RustBridge.withChats(owner) { it.receive() }
            }
        )
        assertEquals("Exact request creates a response only for an authorized contact", allowed, hasResponse(peer))
        if (allowed) requireTransfer(peer, sticker)
    }

    private fun requireTransfer(peer: TestPeer, sticker: ChatSticker) {
        PeerTransition("authorized contact saves the requested pack", RECEIVE_WAIT_MS).await(
            ready = {
                peer.session.chatStickerPackStatus(owner.peerId, sticker.groupId, sticker.author, sticker.id)
                    .state == StickerPackSaveState.SAVED
            },
            advance = {
                RustBridge.withChats(owner) { it.receive() }
                peer.session.receive()
            }
        )
    }

    fun hasPermission(peer: TestPeer) = stickerPair(peer).allowed

    private fun hasResponse(peer: TestPeer) = stickerPair(peer).response

    private fun stickerPair(peer: TestPeer) = androidTestStickerPair(ownerDatabase, peer.peerId, packId)

    private fun authenticatedReceipt(write: AndroidTestStickerEnvelope) =
        androidTestStickerReceived(ownerDatabase, write)

    private fun pendingWrites(peer: TestPeer) = androidTestStickerPending(peer.database.absolutePath).toSet()
}
