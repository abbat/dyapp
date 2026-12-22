package com.dyapp

import org.junit.Assert.assertEquals
import org.junit.Test
import uniffi.dyapp.ChatState
import uniffi.dyapp.ChatSubmission
import uniffi.dyapp.CoreException
import java.util.concurrent.ConcurrentLinkedQueue

/** Drives a committed outbox write through the real UniFFI client and loopback daemon. */
class NativeOutboxRetryTests {
    @Test
    fun aRefusedWriteRetriesAndReachesTheRecipientWithTheCommittedId() {
        TestPeer("outbox-sender").use { sender ->
            TestPeer("outbox-recipient").use { recipient ->
                establish(sender, recipient)
                verifyRetry(sender, recipient)
            }
        }
    }

    private fun establish(sender: TestPeer, recipient: TestPeer) {
        sender.session.sendText(recipient.peerId, "Outbox invitation")
        recipient.awaitMessage(sender.peerId, "outbox invitation") { it.text == "Outbox invitation" }
        recipient.session.sendText(sender.peerId, "Outbox reply")
        sender.awaitMessage(recipient.peerId, "outbox reply") { it.text == "Outbox reply" }
        assertEquals(ChatState.OPEN, sender.session.state(recipient.peerId))
        assertEquals(ChatState.OPEN, recipient.session.state(sender.peerId))
    }

    private fun verifyRetry(sender: TestPeer, recipient: TestPeer) {
        val records = ConcurrentLinkedQueue<String>()
        val queued = NativeMailDiagnostics.observe({ records.add(it) }) {
            temporarilyRefuse(recipient.mailbox) {
                val write = sender.session.submitText(recipient.peerId, PAYLOAD)
                check(write is ChatSubmission.Queued) { "A refused write must have a committed ID" }
                check(records.containsStage("node_acceptance", "refused"))
                records.clear()
                PeerTransition("the sender to reschedule its refused write").await(
                    ready = { records.containsStage("outbox_retry", "completed") },
                    advance = { advanceSender(sender) }
                )
                assertEquals(0, recipient.session.chatHistory(sender.peerId).messages.count { it.text == PAYLOAD })
                write
            }
        }
        verifyDelivered(sender, recipient, queued.id)
    }

    private fun verifyDelivered(sender: TestPeer, recipient: TestPeer, id: ByteArray) {
        PeerTransition("the original outbox ID").await(
            ready = {
                recipient.session.chatHistory(sender.peerId).messages.any {
                    it.author == sender.peerId && it.id.contentEquals(id) && it.text == PAYLOAD
                }
            },
            advance = {
                advanceSender(sender)
                recipient.session.receive()
            }
        )
        recipient.session.receive()
        val copies = recipient.session.chatHistory(sender.peerId).messages.filter { it.text == PAYLOAD }
        assertEquals(1, copies.size)
        check(copies.single().id.contentEquals(id))
    }

    private fun advanceSender(sender: TestPeer) {
        try {
            sender.session.receive()
        } catch (failure: CoreException.Failed) {
            // Retry runs before mailbox receive. The two deliberate refusals can open the sole node's circuit.
            if (failure.message != "node replied NotFound") throw failure
        }
    }

    private fun Iterable<String>.containsStage(stage: String, result: String): Boolean =
        any { it.startsWith("stage=$stage ") && it.endsWith(" result=$result") }

    private fun <T> temporarilyRefuse(mailbox: String, run: () -> T): T {
        changeDenyList("hold", mailbox)
        return try {
            run()
        } finally {
            changeDenyList("release", mailbox)
        }
    }

    private fun changeDenyList(action: String, mailbox: String) {
        postToEmulatorFixture(33_450, "$action/$mailbox", "Mailbox refusal $action", timeoutMs = 65_000)
    }

    private companion object {
        const val PAYLOAD = "Native outbox retry receipt"
    }
}
