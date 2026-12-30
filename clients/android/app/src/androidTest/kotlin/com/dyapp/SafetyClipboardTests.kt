package com.dyapp

import android.content.ClipData
import android.content.ClipboardManager
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.performClick
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test

private const val SENSITIVE_KEY = "android.content.extra.IS_SENSITIVE"
private const val SAFETY_KEY = "com.dyapp.safety_copy"

class SafetyClipboardTests {
    @get:Rule
    val compose = createComposeRule()

    private val context = InstrumentationRegistry.getInstrumentation().targetContext
    private val clipboard = context.getSystemService(ClipboardManager::class.java)
    private val number = "12345 67890 12345 67890"

    @Test
    fun sensitiveCopyExpiresExactlyAfterSixtySeconds() {
        var expiry: Runnable? = null
        var delay = 0L
        show { task, after ->
            expiry = task
            delay = after
        }
        copy()
        assertEquals(60_000L, delay)
        val clip = checkNotNull(clipboard.primaryClip)
        assertTrue(clip.description.extras.getBoolean(SENSITIVE_KEY))
        assertNotNull(clip.description.extras.getString(SAFETY_KEY))
        compose.runOnIdle { checkNotNull(expiry).run() }
        assertNull(clipboard.primaryClip)
    }

    @Test
    fun externalAndStaleCopiesCannotBeClearedByAnOldExpiry() {
        var expiry: Runnable? = null
        show { task, _ -> expiry = task }
        copy()
        val firstExpiry = checkNotNull(expiry)
        val external = ClipData.newPlainText("external", number)
        clipboard.setPrimaryClip(external)
        firstExpiry.run()
        assertEquals(external, clipboard.primaryClip)

        copy()
        val secondExpiry = checkNotNull(expiry)
        val secondClip = clipboard.primaryClip
        assertNotEquals(external, secondClip)
        firstExpiry.run()
        assertEquals(secondClip, clipboard.primaryClip)
        secondExpiry.run()
        assertNull(clipboard.primaryClip)
    }

    private fun show(scheduleExpiry: (Runnable, Long) -> Unit) {
        compose.setContent { SafetyCopyButton(number, scheduleExpiry) }
    }

    private fun copy() {
        compose.onNodeWithTag("safety-copy").performClick()
        compose.onNodeWithTag("safety-copy-confirm").performClick()
    }
}
