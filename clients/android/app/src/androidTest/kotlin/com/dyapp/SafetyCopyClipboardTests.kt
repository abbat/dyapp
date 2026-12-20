package com.dyapp

import android.content.ClipData
import android.content.ClipDescription
import android.content.ClipboardManager
import androidx.compose.material3.MaterialTheme
import androidx.compose.ui.test.assertTextEquals
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.performClick
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test

class SafetyCopyClipboardTests {
    @get:Rule
    val compose = createComposeRule()

    @Test
    fun expiryClearsTheSensitiveCopyAndPreservesAnIdenticalReplacement() {
        val context = InstrumentationRegistry.getInstrumentation().targetContext
        val clipboard = context.getSystemService(ClipboardManager::class.java)
        val number = "00000 00000"
        val expiries = mutableListOf<Runnable>()
        compose.setContent {
            MaterialTheme {
                SafetyCopyButton(number) { expire, delayMillis ->
                    assertEquals(60_000L, delayMillis)
                    expiries += expire
                }
            }
        }

        confirmCopy()
        compose.onNodeWithTag("safety-copy-result").assertTextEquals(context.getString(R.string.safety_copied))
        compose.runOnIdle { checkOwnedClipExpires(clipboard, number, expiries.single()) }

        confirmCopy()
        compose.runOnIdle {
            assertEquals(2, expiries.size)
            val replacementLabel = "Replacement"
            clipboard.setPrimaryClip(ClipData.newPlainText(replacementLabel, number))
            expiries.last().run()
            val replacement = checkNotNull(clipboard.primaryClip)
            assertEquals(replacementLabel, replacement.description.label.toString())
            assertEquals(number, replacement.getItemAt(0).text.toString())
        }
    }

    private fun checkOwnedClipExpires(clipboard: ClipboardManager, number: String, expiry: Runnable) {
        val original = checkNotNull(clipboard.primaryClip)
        assertEquals(number, original.getItemAt(0).text.toString())
        assertTrue(original.description.extras?.getBoolean(ClipDescription.EXTRA_IS_SENSITIVE) == true)
        expiry.run()
        assertFalse(clipboard.hasPrimaryClip())
    }

    private fun confirmCopy() {
        compose.onNodeWithTag("safety-copy").performClick()
        compose.onNodeWithTag("safety-copy-confirm").performClick()
    }
}
