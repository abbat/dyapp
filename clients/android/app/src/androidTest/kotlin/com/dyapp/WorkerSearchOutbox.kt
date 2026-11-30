package com.dyapp

import android.app.job.JobScheduler
import android.content.ComponentName
import android.content.Context
import android.os.ParcelFileDescriptor
import android.os.SystemClock
import android.util.Log
import androidx.test.platform.app.InstrumentationRegistry
import org.json.JSONObject
import uniffi.dyapp.MobileIdentityRegistry
import uniffi.dyapp.MobileSearchOutbox
import uniffi.dyapp.MobileSlotLayout
import uniffi.dyapp.ProfileSearcher
import uniffi.dyapp.SearchOutboxStatus
import uniffi.dyapp.setTestProfilePowBits
import java.io.File

private const val SEARCH_WINDOW_LIMIT_MS = 600_000L

/** Prepares a real signed queue and records the native deadline for the reboot assertions. */
internal class WorkerSearchOutbox(private val context: Context, private val owner: Opened.Ready) {
    private val checkpoint = PeerCheckpoint(File(context.filesDir, "worker-search-outbox.json"))

    fun prepare() = withOutbox { outbox ->
        check(outbox.poll() == SearchOutboxStatus.Idle) { "Initial search publication was not acknowledged" }
        val tag = "outbox-${owner.peerId.takeLast(16).lowercase()}"
        val draft = loadDraft(owner).copy(interests = listOf(tag))
        saveDraft(owner, draft)
        solveWorkerProfile(owner)
        val published = withSearchOutboxChange {
            RustBridge.withChats(owner) { it.publishProfile(true) }
        }
        check(published.draft.interests == listOf(tag)) { "Updated profile was not accepted by the node" }
        val scheduled = requireScheduled(outbox.status())
        val scheduler = context.getSystemService(JobScheduler::class.java)
        val job = checkNotNull(scheduler.getPendingJob(SEARCH_OUTBOX_JOB_ID)) {
            "Queue-changing publication did not register the search job"
        }
        check(job.isPersisted && job.service == ComponentName(context, MailJob::class.java)) {
            "Search job must persist and target the production MailJob"
        }
        checkNotNull(job.requiredNetwork) { "Search job must wait for network availability" }
        checkpoint.write(
            JSONObject().put("owner", owner.peerId).put("readyAt", scheduled.readyAt.toString()).put("tag", tag)
        )
    }

    fun verifyNotIndexed(seeker: Opened.Ready) = withSearch(seeker) { searcher, filters ->
        check(completeSearch(searcher, filters).profiles.isEmpty()) {
            "Queued update reached the index before its deadline"
        }
    }

    fun awaitDelivery(seeker: Opened.Ready) {
        val directory = RustBridge.withKey(owner) { dir, _ -> File(dir) }
        MailStorageSignal(directory).use { signal ->
            withOutbox { outbox ->
                requestDelivery(outbox, signal)
                PeerTransition("search acknowledgement").awaitSignal(
                    ready = { outbox.status() == SearchOutboxStatus.Idle },
                    advance = { remaining ->
                        check(signal.awaitChange(remaining)) {
                            val pending = context.getSystemService(JobScheduler::class.java)
                                .getPendingJob(SEARCH_OUTBOX_JOB_ID)
                            "No search acknowledgement signal: status=${outbox.status()}, job=$pending"
                        }
                    }
                )
            }
        }
        Log.i("WorkerSearchOutbox", "Search acknowledgement observed")
        verifyDelivered(seeker)
    }

    private fun requestDelivery(outbox: MobileSearchOutbox, signal: MailStorageSignal) {
        val status = outbox.status()
        if (status == SearchOutboxStatus.Idle) return
        val readyAt = requireScheduled(status).readyAt.toLong()
        val remaining = readyAt * 1_000L - System.currentTimeMillis()
        check(remaining <= SEARCH_WINDOW_LIMIT_MS) { "Unexpected search publication deadline: $readyAt" }
        Log.i("WorkerSearchOutbox", "Remaining native search window: ${remaining.coerceAtLeast(0)} ms")
        if (awaitEarlyAcknowledgement(outbox, signal)) return
        dispatchSearchJob(outbox)
    }

    private fun awaitEarlyAcknowledgement(
        outbox: MobileSearchOutbox,
        signal: MailStorageSignal
    ): Boolean {
        val watchdog = SystemClock.elapsedRealtime() + SEARCH_WINDOW_LIMIT_MS
        while (true) {
            val status = outbox.status()
            if (status == SearchOutboxStatus.Idle) return true
            val deadline = requireScheduled(status).readyAt.toLong() * 1_000L
            // Rust admits this record using Unix time. Recheck it after each wake,
            // including expiry of the wait, because the guest wall clock can move.
            val remaining = deadline - System.currentTimeMillis()
            if (remaining <= 0) return false
            val budget = watchdog - SystemClock.elapsedRealtime()
            check(budget > 0) { "Guest clock did not reach the native search deadline: $deadline" }
            signal.awaitChange(minOf(remaining, budget))
        }
    }

    private fun dispatchSearchJob(outbox: MobileSearchOutbox) {
        // The guest can reach the node but Android does not validate the guest network.
        val automation = InstrumentationRegistry.getInstrumentation().uiAutomation
        val command = "cmd jobscheduler run -f com.dyapp $SEARCH_OUTBOX_JOB_ID"
        val reply = ParcelFileDescriptor.AutoCloseInputStream(automation.executeShellCommand(command))
            .bufferedReader()
            .use { it.readText() }
        check(reply.contains("Running job") || outbox.status() == SearchOutboxStatus.Idle) {
            "Search job dispatch failed: $reply"
        }
        Log.i("WorkerSearchOutbox", "Search job dispatch completed")
    }

    private fun verifyDelivered(seeker: Opened.Ready) = withSearch(seeker) { searcher, filters ->
        // The fixture publishes with four-bit proof; keep production defaults through worker acknowledgement.
        setTestProfilePowBits(4u)
        val found = completeSearch(searcher, filters, owner.peerId).profiles.single()
        check(found.peerId == owner.peerId && found.draft.interests == listOf(filters.interest)) {
            "Search node did not return the queued projection for its owner"
        }
    }

    private fun withSearch(
        seeker: Opened.Ready,
        checkIndex: (ProfileSearcher, SearchFilters) -> Unit,
    ) {
        val tag = checkpoint.read().getString("tag")
        seeker.profileSearcher().use { searcher ->
            val filters = SearchFilters(emptyList())
            filters.offered = completeSearch(searcher, filters).offered
            check(19u in filters.offered) { "Worker node does not offer interest search" }
            filters.interest = tag
            checkIndex(searcher, filters)
        }
    }

    fun verifyWithAnotherSelection() {
        val alternate = WorkerPeerFixture(
            context.noBackupFilesDir,
            File(context.filesDir, "worker-search-alternate.json")
        )
        val selected = alternate.prepare()
        try {
            check(selected.peerId != owner.peerId) { "Expected a distinct active identity" }
            verify()
            WorkerSearchOutbox(context, selected).withOutbox { outbox ->
                check(outbox.status() == SearchOutboxStatus.Idle) {
                    "The selected identity unexpectedly acquired search work"
                }
            }
        } finally {
            alternate.cleanup()
        }
    }

    fun verify() = withOutbox { outbox ->
        val saved = checkpoint.read()
        check(saved.getString("owner") == owner.peerId) { "Search outbox owner changed" }
        val scheduled = requireScheduled(outbox.status())
        check(saved.getString("readyAt") == scheduled.readyAt.toString()) { "Search outbox deadline changed" }
    }

    private fun requireScheduled(status: SearchOutboxStatus): SearchOutboxStatus.Scheduled {
        check(status is SearchOutboxStatus.Scheduled) { "Expected a queued search publication, got $status" }
        return status
    }

    private fun <T> withOutbox(action: (MobileSearchOutbox) -> T): T =
        MobileIdentityRegistry(context.noBackupFilesDir.absolutePath, MobileSlotLayout.ANDROID, NativeSlotKeys)
            .use { registry -> MobileSearchOutbox(registry, owner.slot.id, owner.peerId).use(action) }
}
