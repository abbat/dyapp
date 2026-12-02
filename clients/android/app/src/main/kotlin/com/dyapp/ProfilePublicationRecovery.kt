package com.dyapp

import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.ensureActive
import kotlinx.coroutines.withContext
import uniffi.dyapp.ProfilePublished

/** Recover only the saved owner-bound job. Each proof batch leaves a durable cursor. */
internal suspend fun resumeConfirmedPublication(opened: Opened.Ready): ProfilePublished? =
    withContext(Dispatchers.IO) {
        val pending = runCatching {
            RustBridge.withChats(opened) { it.pendingPublicationId() }
        }.getOrElse { return@withContext null }
        if (pending == null) return@withContext reconcileDispatchedPublication(opened)
        if (!finishSavedProof(opened, pending)) return@withContext null
        publishConfirmed(opened, pending).getOrNull()
    }

internal suspend fun publishConfirmed(opened: Opened.Ready, id: ByteArray): Result<ProfilePublished> =
    withContext(Dispatchers.IO) {
        runCatching {
            withSearchOutboxChange { RustBridge.withChats(opened) { it.publishConfirmedProfile(id) } }
        }
    }

private fun reconcileDispatchedPublication(opened: Opened.Ready): ProfilePublished? =
    runCatching {
        withSearchOutboxChange { RustBridge.withChats(opened) { it.resumeProfilePublication() } }
    }.getOrNull()

private suspend fun finishSavedProof(opened: Opened.Ready, id: ByteArray): Boolean {
    val solved = runCatching {
        withNativeResource(opened::profileSolver) { solve ->
            var ready = false
            while (!ready) {
                currentCoroutineContext().ensureActive()
                ready = solve.runSavedStep(id).solved
            }
        }
    }.isSuccess
    currentCoroutineContext().ensureActive()
    return solved
}
