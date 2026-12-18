package com.dyapp

import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.CoroutineStart
import kotlinx.coroutines.async
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withTimeout
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit

private const val INTEREST_SAVE_DEADLINE_MS = 60_000L

class ProfileInterestEditorTests {
    @Test
    fun explicitlyRemovingEveryInterestClearsSavedTags() = runBlocking {
        val editor = ProfileEditor(ProfileDraft(interests = listOf("music")), "en")
        editor.interests.value = listOf("tea, coffee", "music")
        assertEquals(
            R.string.profile_saved,
            editor.save { assertEquals(listOf("tea, coffee", "music"), it.interests) }
        )
        assertFalse(editor.unsaved)
        editor.interests.value = emptyList()
        assertEquals(R.string.profile_saved, editor.save { assertEquals(emptyList<String>(), it.interests) })
        assertFalse(editor.unsaved)
        assertEquals(R.string.profile_saved, editor.save { assertNull(it.interests) })
    }

    @Test
    fun untouchedTagsRemainUnmentioned() = runBlocking {
        val editor = ProfileEditor(ProfileDraft(interests = listOf("music")), "en")
        editor.name.value = "Changed"
        assertEquals(R.string.profile_saved, editor.save { assertNull(it.interests) })
    }

    @Test
    fun lateSuccessRetainsNewInputAndAnUndoStillReplacesTheCommittedTags() = runBlocking {
        val editor = ProfileEditor(ProfileDraft(interests = listOf("original")), "en")
        val entered = CompletableDeferred<Unit>()
        val release = CountDownLatch(1)
        editor.interests.value = listOf("first")
        val saving = async(start = CoroutineStart.UNDISPATCHED) {
            editor.save {
                entered.complete(Unit)
                check(release.await(INTEREST_SAVE_DEADLINE_MS, TimeUnit.MILLISECONDS))
                assertEquals(listOf("first"), it.interests)
            }
        }
        try {
            withTimeout(INTEREST_SAVE_DEADLINE_MS) { entered.await() }
            editor.interests.value = listOf("newer")
        } finally {
            release.countDown()
        }
        assertEquals(R.string.profile_saved, withTimeout(INTEREST_SAVE_DEADLINE_MS) { saving.await() })
        assertEquals(listOf("newer"), editor.interests.value)
        assertTrue(editor.unsaved)
        editor.interests.value = listOf("original")
        assertEquals(R.string.profile_saved, editor.save { assertEquals(listOf("original"), it.interests) })
        assertFalse(editor.unsaved)
    }
}
