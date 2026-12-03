package com.dyapp

import android.content.Context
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
        assertTrue(preferences.edit().putString(AUTO_REQUESTED, "true").commit())
        org.junit.Assert.assertFalse(preferences.hasRequestedLanPermission())
        assertTrue(preferences.edit().putBoolean(AUTO_REQUESTED, true).commit())
        assertTrue(preferences.hasRequestedLanPermission())
    }

    @Test
    fun unexpectedPreferenceTypeUsesSystemFallback() {
        val context = InstrumentationRegistry.getInstrumentation().targetContext
        val preferences = context.getSharedPreferences(UUID.randomUUID().toString(), Context.MODE_PRIVATE)
        assertTrue(preferences.edit().putBoolean("theme", true).putInt("language", 1).commit())
        assertNull(preferences.appearanceString("theme"))
        assertNull(preferences.appearanceString("language"))
    }
}
