package com.dyapp

import org.junit.Assert.assertTrue
import uniffi.dyapp.ChatMessage
import uniffi.dyapp.ChatSession

internal val cleanWireUnicode =
    "leftright \u00e9 q" + "\u0301".repeat(4) +
        " \ud83d\udc69\ud83c\udffd\u200d\ud83d\ude80 \u0645\u06cc\u200c\u0631\u0648\u0645"
internal const val WIRE_WORD_BYTES = 64 * 1024

/** The external peer submits the bytes unchanged, so the receiving JNI view must clean them. */
internal class IncomingTextChecks(private val session: ChatSession) {
    fun verify(host: HostPhotoPeer) {
        val unicode = receive(host, "unicode")
        assertTrue("The Unicode text projection differed", unicode.text == cleanWireUnicode)
        val word = checkNotNull(receive(host, "max_word").text)
        assertTrue("The protocol-sized word changed", word.length == WIRE_WORD_BYTES && word.all { it == 'x' })
    }

    private fun receive(host: HostPhotoPeer, fixture: String): ChatMessage {
        val submitted = host.textFixture(fixture)
        val accepted = submitted.getBoolean("accepted")
        val id = submitted.photoHostBytes("id", 16)
        var message: ChatMessage? = null
        PeerTransition("wire chat text $fixture").await(
            ready = {
                message = session.chatHistory(host.peerId).messages.singleOrNull {
                    it.author == host.peerId && it.id.contentEquals(id)
                }
                message != null
            },
            advance = {
                if (!accepted) host.receive()
                session.receive()
            }
        )
        return checkNotNull(message)
    }
}
