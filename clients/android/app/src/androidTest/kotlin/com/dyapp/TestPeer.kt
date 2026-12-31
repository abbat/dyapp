package com.dyapp

import android.graphics.Bitmap
import android.graphics.Color
import androidx.core.graphics.createBitmap
import androidx.test.platform.app.InstrumentationRegistry
import uniffi.dyapp.ChatMessage
import uniffi.dyapp.ChatSession
import uniffi.dyapp.ConnectionCheck
import uniffi.dyapp.IdentityKey
import uniffi.dyapp.NetworkSettings
import uniffi.dyapp.ProfileSolve
import uniffi.dyapp.PublicProfileDraft
import uniffi.dyapp.SeedRow
import uniffi.dyapp.addProfilePhoto
import uniffi.dyapp.newChatStateKey
import uniffi.dyapp.saveProfileDraft
import uniffi.dyapp.setTestNodeIdPowBits
import uniffi.dyapp.setTestProfilePowBits
import java.io.ByteArrayOutputStream
import java.io.File

internal const val PEER_WAIT_MS = 180_000L

private fun redPng(): ByteArray {
    val bitmap = createBitmap(640, 480, Bitmap.Config.ARGB_8888).apply { eraseColor(Color.RED) }
    return ByteArrayOutputStream().also { bitmap.compress(Bitmap.CompressFormat.PNG, 100, it) }.toByteArray()
}

/**
 * A second identity that the test drives through the FFI, as the other phone would: its own
 * folder outside the identity slots, the local node as its network and a published profile.
 */
internal class TestPeer(name: String, photo: Boolean = false) : AutoCloseable {
    // The cache, not noBackupFilesDir: the app would list a folder there as a broken identity.
    private val dir = File(InstrumentationRegistry.getInstrumentation().targetContext.cacheDir, "peer-$name")
        .apply {
            deleteRecursively()
            mkdirs()
        }
    val database: File get() = File(dir, "client.db")
    private val path = dir.absolutePath
    private val alias = "dyapp-test-peer:$name"
    private val key = IdentityKey.generate()
    private val device = IdentityKey.generate()
    private val store = PlatformKeyStore(alias)
    private val stateKey = newChatStateKey(store)
    val peerId: String = key.peerId()
    val mailbox: String = device.peerId()
    var session: ChatSession
        private set

    init {
        setTestNodeIdPowBits(8u)
        setTestProfilePowBits(4u)
        saveProfileDraft(
            path,
            key,
            PublicProfileDraft(
                gender = 1u, orientation = 0u, relationshipGoal = 0u, rolePreference = 0u, careerAmbition = 0u,
                financialPhilosophy = 0u, employmentStatus = 0u, fitnessLevel = 0u, zodiac = 0u,
                birthYear = 1990u, birthMonth = 1u, birthDay = 1u, country = "", place = "",
            )
        )
        activateLocalNode()
        ProfileSolve(path, key).use { solve ->
            var solved = false
            PeerTransition("test peer profile proof").await({ solved }) { solved = solve.runStep(true).solved }
        }
        if (photo) {
            val prepared = preparePhoto(redPng())
            addProfilePhoto(path, key, prepared.full, prepared.thumbnail)
        }
        session = ChatSession.open(path, key, device, store, stateKey)
        session.publishProfile(true)
    }

    // A cold emulator's first dial can outlast one check, as in the UI helper.
    private fun activateLocalNode() = ConnectionCheck(path).use { checker ->
        // The local node runs the public network: an empty name, as in NetworkDraftTests.
        val settings = NetworkSettings(listOf(LOCAL_NODE), "")
        var rows = emptyList<SeedRow>()
        var activated = false
        try {
            PeerTransition("test peer activation of $LOCAL_NODE").awaitSignal({ activated }) { remaining ->
                rows = checker.run(settings, minOf(CHECK_WAIT_MS, remaining).toUInt())
                activated = runCatching { checker.activate() }.isSuccess
            }
        } catch (failure: IllegalStateException) {
            throw IllegalStateException("The test peer could not activate $LOCAL_NODE: $rows", failure)
        }
    }

    /** Receives until a message from [author] in their chat satisfies [match]. */
    fun awaitMessage(author: String, what: String, match: (ChatMessage) -> Boolean) {
        PeerTransition(what).await(
            ready = { session.chatHistory(author).messages.any { it.author == author && match(it) } },
            // receive returns only after mailbox application; its completion drives the next read.
            advance = { session.receive() }
        )
    }

    /** Receives until the exact message has one reaction from [reactor], or none after removal. */
    fun awaitReaction(target: ChatMessage, emoji: String, reactor: String, present: Boolean) {
        PeerTransition("reaction $emoji from $reactor present=$present").await(
            ready = {
                val reactions = session.chatHistory(target.author).messages.firstOrNull {
                    it.groupId.contentEquals(target.groupId) && it.author == target.author &&
                        it.id.contentEquals(target.id)
                }?.reactions.orEmpty()
                val view = reactions.singleOrNull { it.emoji == emoji }
                val found = view?.let { it.count == 1uL && it.reactors.contains(reactor) } == true
                found == present
            },
            advance = { session.receive() }
        )
    }

    /** Reopens the same native state and mailbox lease after a real session close. */
    fun restart() {
        session.close()
        session = ChatSession.open(path, key, device, store, stateKey)
        session.receive()
    }

    /** Receives until this peer's exact own text carries the other identity's read mark. */
    fun awaitRead(author: String, text: String) {
        PeerTransition("the read receipt").await(
            ready = {
                session.chatHistory(author).messages.any {
                    it.author == peerId && it.text == text && it.read
                }
            },
            advance = { session.receive() }
        )
    }

    override fun close() {
        session.close()
        key.close()
        device.close()
        PlatformKeyStore.delete(alias)
        dir.deleteRecursively()
    }
}
