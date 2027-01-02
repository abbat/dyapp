package com.dyapp

import org.junit.Assert.assertThrows
import org.junit.Test

class OsBaselineTests {
    @Test
    fun android12AndNewerAreSupported() {
        requireSupportedAndroid(31)
        requireSupportedAndroid(37)
    }

    @Test
    fun olderAndroidIsRefused() {
        assertThrows(IllegalStateException::class.java) { requireSupportedAndroid(30) }
    }

    @Test
    fun unknownAndroidVersionIsRefused() {
        assertThrows(IllegalStateException::class.java) { requireSupportedAndroid(null) }
    }
}
