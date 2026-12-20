package com.dyapp

import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.cancelAndJoin
import kotlinx.coroutines.launch
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withTimeout
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import uniffi.dyapp.ContactVerificationState
import uniffi.dyapp.MobileQrMatrix
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit

private val unverified = ContactVerificationState(verified = false, newDevice = false)
private val changed = ContactVerificationState(verified = false, newDevice = true)
private val verified = ContactVerificationState(verified = true, newDevice = false)
private val sample = ContactSafetyCode("sample", MobileQrMatrix(1, listOf(true)))

class ContactSafetyStateTests {
    @Test
    fun readingIsPassiveAndDeviceNoticeRequiresSeparateAcknowledgement() = runBlocking {
        var native = changed
        val actions = mutableListOf<ContactSafetyAction>()
        val state = ContactSafetyState(
            ContactSafetyCalls({ native }, { sample }) { action ->
                actions += action
                native = if (action == ContactSafetyAction.CONFIRM) verified else unverified
                native
            },
        )

        state.refresh()
        assertEquals(sample, state.code)
        assertEquals(changed, state.verification)
        state.perform(ContactSafetyAction.CONFIRM)
        assertEquals(emptyList<ContactSafetyAction>(), actions)
        state.perform(ContactSafetyAction.ACKNOWLEDGE)
        assertEquals(unverified, state.verification)
        state.perform(ContactSafetyAction.CONFIRM)
        assertEquals(verified, state.verification)
        state.perform(ContactSafetyAction.REMOVE_MARK)
        assertEquals(unverified, state.verification)
        assertEquals(
            listOf(ContactSafetyAction.ACKNOWLEDGE, ContactSafetyAction.CONFIRM, ContactSafetyAction.REMOVE_MARK),
            actions,
        )
    }

    @Test
    fun failedReadDropsAnEarlierVerifiedMark() = runBlocking {
        var readable = true
        val state = ContactSafetyState(
            ContactSafetyCalls(
                read = {
                    check(readable)
                    verified
                },
                display = { sample },
                apply = { error("Unrequested mutation") },
            ),
        )
        state.refresh()
        assertEquals(verified, state.verification)

        readable = false
        state.refresh()
        assertNull(state.verification)
        assertNull(state.code)
        assertTrue(state.failed)
    }

    @Test
    fun cancelledOpeningCannotPublishItsLateRead() = runBlocking {
        val entered = CompletableDeferred<Unit>()
        val release = CountDownLatch(1)
        val state = ContactSafetyState(
            ContactSafetyCalls(
                read = {
                    entered.complete(Unit)
                    check(release.await(5, TimeUnit.SECONDS))
                    verified
                },
                display = { sample },
                apply = { error("Unrequested mutation") },
            ),
        )
        val reading = launch { state.refresh() }
        try {
            withTimeout(5_000) { entered.await() }
        } finally {
            reading.cancel()
            release.countDown()
        }
        withTimeout(5_000) { reading.cancelAndJoin() }
        assertNull(state.verification)
        assertFalse(state.loading)
    }
}
