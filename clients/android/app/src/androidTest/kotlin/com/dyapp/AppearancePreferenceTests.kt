package com.dyapp

import android.content.Context
import androidx.core.content.edit
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.util.UUID

class AppearancePreferenceTests {
    @Test
    fun wrongTypeLanMarkerDoesNotBlockTheFirstPrompt() {
        val context = InstrumentationRegistry.getInstrumentation().targetContext
        val preferences = context.getSharedPreferences(UUID.randomUUID().toString(), Context.MODE_PRIVATE)
        preferences.edit(commit = true) { putString(AUTO_REQUESTED, "true") }
        org.junit.Assert.assertFalse(preferences.hasRequestedLanPermission())
        preferences.edit(commit = true) { putBoolean(AUTO_REQUESTED, true) }
        assertTrue(preferences.hasRequestedLanPermission())
    }

    @Test
    fun unexpectedPreferenceTypeUsesSystemFallback() {
        val context = InstrumentationRegistry.getInstrumentation().targetContext
        val preferences = context.getSharedPreferences(UUID.randomUUID().toString(), Context.MODE_PRIVATE)
        preferences.edit(commit = true) {
            putBoolean("theme", true)
            putInt("language", 1)
        }
        assertNull(preferences.appearanceString("theme"))
        assertNull(preferences.appearanceString("language"))
    }
}
