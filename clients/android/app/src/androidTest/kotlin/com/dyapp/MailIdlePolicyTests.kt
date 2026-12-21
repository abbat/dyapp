package com.dyapp

import android.content.Context
import androidx.test.filters.SdkSuppress
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Assume.assumeTrue
import org.junit.Test
import java.io.File

private const val IDLE_MAIL_BODY = "Android photo fixture"
private const val IDLE_MAIL_CHECKPOINT = "idle-mail.json"

/** The host drives JobScheduler and invokes this test in separate preparation and readback processes. */
@SdkSuppress(maxSdkVersion = 31)
class MailIdlePolicyTests {
    private val context: Context = InstrumentationRegistry.getInstrumentation().targetContext
    private val fixture = WorkerPeerFixture(
        context.noBackupFilesDir,
        File(context.filesDir, "idle-mail-peer.json"),
    )
    private val file = File(context.filesDir, IDLE_MAIL_CHECKPOINT)

    @Test
    fun periodicMailSurvivesIdlePolicy() {
        val phase = InstrumentationRegistry.getArguments().getString("idleMailPhase")
        assumeTrue("Requires a disposable idle-policy guest", phase != null)
        when (phase) {
            "prepare" -> prepare()
            "verify" -> verifyDelivery()
            "cleanup" -> fixture.cleanup()
            else -> error("Unknown idle mail phase: $phase")
        }
    }

    private fun prepare() {
        workerTestPolicy()
        val owner = fixture.prepare()
        publishWorkerPeer(owner)
        HostPhotoPeer(owner.peerId).use { host ->
            RustBridge.withChats(owner) { host.establish(it, "idle mail invitation") }
            val record = WorkerMailRecord(file, owner.peerId, host.peerId)
            record.begin()
            val sent = host.text()
            check(sent.getBoolean("accepted")) { "Host did not submit the idle mail to the node" }
            val messageId = sent.photoHostBytes("id", 16)
            check(!workerMessagePresent(owner, host.peerId, messageId, IDLE_MAIL_BODY)) {
                "Idle mail was already present before starting the scheduler check"
            }
            record.record(IDLE_MAIL_BODY, messageId)
        }
    }

    private fun verifyDelivery() {
        val owner = fixture.reopen()
        val host = PeerCheckpoint(file).read().getString("counterpart")
        val record = WorkerMailRecord(file, owner.peerId, host)
        record.requireFreshProcess()
        check(workerMessagePresent(owner, host, record.id(IDLE_MAIL_BODY), IDLE_MAIL_BODY)) {
            "The periodic job did not commit the expected host message"
        }
    }
}
