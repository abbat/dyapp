package com.dyapp

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class GroupWriteStateTests {
    @Test
    fun retiredAndReplacedOpeningsRejectLateCompletions() {
        val state = GroupWriteState()
        state.show(GroupWriteKind.JOIN)
        val retired = state.opening
        assertTrue(state.admit(retired))
        state.retire(retired)
        state.complete(retired, Result.success(null))
        assertNull(state.kind)
        assertFalse(state.submitted)

        state.show(GroupWriteKind.CREATE)
        val replaced = state.opening
        assertTrue(state.admit(replaced))
        state.retire(replaced)
        state.show(GroupWriteKind.INVITE)
        state.complete(replaced, Result.success("secret"))
        assertEquals(GroupWriteKind.INVITE, state.kind)
        assertNull(state.inviteLink)
        assertFalse(state.submitted)
    }

    @Test
    fun submissionRunsOnceAndFailureKeepsTheCurrentOpening() {
        val state = GroupWriteState()
        state.show(GroupWriteKind.INVITE)
        val opening = state.opening
        assertTrue(state.admit(opening))
        assertFalse(state.admit(opening))
        state.complete(opening, Result.failure(IllegalStateException("network")))
        assertTrue(state.failed)
        assertEquals(GroupWriteKind.INVITE, state.kind)
        assertTrue(state.admit(opening))
        state.complete(opening, Result.success("invite"))
        assertEquals("invite", state.inviteLink)
        assertFalse(state.admit(opening))
    }
}
