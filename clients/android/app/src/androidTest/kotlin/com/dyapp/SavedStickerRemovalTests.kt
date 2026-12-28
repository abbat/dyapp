package com.dyapp

import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import uniffi.dyapp.SavedStickerPackEntry
import uniffi.dyapp.SavedStickerPackPage
import uniffi.dyapp.SavedStickerPackState
import java.util.concurrent.atomic.AtomicInteger

class SavedStickerRemovalTests {
    @Test
    fun rejectedRemovalSurfacesFailureWithoutRepeating() = runBlocking {
        val selected = SavedStickerPackEntry(
            ByteArray(32) { 1 },
            19uL,
            SavedStickerPackState.Unreadable("controlled unreadable content")
        )
        val initial = SavedStickerPackPage(listOf(selected), null, 19uL, 0uL)
        val empty = SavedStickerPackPage(emptyList(), null, 19uL, 0uL)
        val writes = AtomicInteger()
        val calls = SavedStickerCalls({ empty }, { error("unexpected import") }, {
            writes.incrementAndGet()
            false
        })
        val state = SavedStickerPresentation()
        state.refresh(
            SavedStickerCalls(
                { initial },
                { error("unexpected import") },
                { error("unexpected removal") }
            )
        )
        state.askRemove(selected)
        val confirmation = checkNotNull(state.pending)
        state.confirmRemove(calls, confirmation)
        assertTrue(state.operationFailed)
        state.confirmRemove(calls, confirmation)
        assertEquals(1, writes.get())
    }
}
