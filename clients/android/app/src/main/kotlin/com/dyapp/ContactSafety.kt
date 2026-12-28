package com.dyapp

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.ensureActive
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext
import uniffi.dyapp.ContactVerificationState
import uniffi.dyapp.MobileQrMatrix
import uniffi.dyapp.safetyNumberText
import uniffi.dyapp.safetyQrMatrix
import uniffi.dyapp.safetyQrPayload

internal data class ContactSafetyCode(val number: String, val matrix: MobileQrMatrix)
internal enum class ContactSafetyAction { CONFIRM, REMOVE_MARK, ACKNOWLEDGE }

internal class ContactSafetyCalls(
    val read: () -> ContactVerificationState,
    val display: () -> ContactSafetyCode,
    val apply: (ContactSafetyAction) -> ContactVerificationState,
)

internal fun contactSafetyCalls(feed: ChatFeed, peer: String) = ContactSafetyCalls(
    read = { RustBridge.withChats(feed.opened) { it.contactVerification(peer) } },
    display = { contactSafetyCode(feed.opened.peerId, peer) },
    apply = { action ->
        RustBridge.withChats(feed.opened) { session ->
            when (action) {
                ContactSafetyAction.CONFIRM -> session.confirmContact(peer)
                ContactSafetyAction.REMOVE_MARK -> session.unverifyContact(peer)
                ContactSafetyAction.ACKNOWLEDGE -> session.acknowledgeContactDevices(peer)
            }
            session.contactVerification(peer)
        }.also { runCatching { feed.read() }.getOrDefault(Unit) }
    },
)

internal fun contactSafetyCode(owner: String, peer: String): ContactSafetyCode {
    val number = checkNotNull(safetyNumberText(owner, peer))
    val payload = checkNotNull(safetyQrPayload(owner, peer))
    return ContactSafetyCode(number, checkNotNull(safetyQrMatrix(payload)))
}

internal fun ChatFeed.contactSafetyMarks(peers: List<String>): Map<String, ContactVerificationState> = runCatching {
    RustBridge.withChats(opened) { session ->
        peers.mapNotNull { peer -> runCatching { peer to session.contactVerification(peer) }.getOrNull() }.toMap()
    }
}.getOrDefault(emptyMap())

/** A single opening keeps native results bound to its retained owner and selected peer. */
internal class ContactSafetyState(private val calls: ContactSafetyCalls) {
    private val refreshAdmission = Mutex()
    var verification by mutableStateOf<ContactVerificationState?>(null)
        private set
    var code by mutableStateOf<ContactSafetyCode?>(null)
        private set
    var loading by mutableStateOf(false)
        private set
    var failed by mutableStateOf(false)
        private set
    var action by mutableStateOf<ContactSafetyAction?>(null)
        private set

    suspend fun refresh() {
        // A replaced effect can start while its canceled native read is still draining.
        refreshAdmission.withLock {
            if (action != null) return@withLock
            loading = true
            failed = false
            try {
                val result = withContext(Dispatchers.IO) { runCatching { calls.read() to calls.display() } }
                currentCoroutineContext().ensureActive()
                result.onSuccess { (status, shown) ->
                    verification = status
                    code = shown
                }.onFailure {
                    verification = null
                    code = null
                    failed = true
                }
            } finally {
                loading = false
            }
        }
    }

    fun canPerform(request: ContactSafetyAction): Boolean =
        action == null && !loading && verification?.let { admits(it, request) } == true

    suspend fun perform(request: ContactSafetyAction) {
        if (!canPerform(request)) return
        action = request
        failed = false
        try {
            val result = withContext(Dispatchers.IO) { runCatching { calls.apply(request) } }
            currentCoroutineContext().ensureActive()
            result.onSuccess { verification = it }.onFailure {
                verification = null
                failed = true
            }
        } finally {
            action = null
        }
    }

    private fun admits(status: ContactVerificationState, request: ContactSafetyAction): Boolean =
        when (request) {
            ContactSafetyAction.CONFIRM -> code != null && !status.verified && !status.newDevice
            ContactSafetyAction.REMOVE_MARK -> status.verified
            ContactSafetyAction.ACKNOWLEDGE -> status.newDevice
        }
}
