package com.dyapp

import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class SnapshotPolicyTests {
    @Test
    fun recentsAreAlwaysHiddenAndLegacyAlwaysBlocksScreenshots() {
        for (sdk in 31..32) {
            for (hidden in listOf(false, true)) {
                for (blocked in listOf(false, true)) {
                    val policy = snapshotPolicy(hidden, blocked, sdk)
                    assertFalse(policy.recentsEnabled)
                    assertTrue(policy.secure)
                }
            }
        }
    }

    @Test
    fun modernAndroidSeparatesRecentsFromScreenshotBlocking() {
        for (sdk in 33..37) {
            assertFalse(snapshotPolicy(hidden = false, screenshotsBlocked = false, sdkInt = sdk).recentsEnabled)
            assertFalse(snapshotPolicy(hidden = false, screenshotsBlocked = false, sdkInt = sdk).secure)
            assertTrue(snapshotPolicy(hidden = true, screenshotsBlocked = false, sdkInt = sdk).secure)
            assertTrue(snapshotPolicy(hidden = false, screenshotsBlocked = true, sdkInt = sdk).secure)
            assertTrue(snapshotPolicy(hidden = true, screenshotsBlocked = true, sdkInt = sdk).secure)
        }
    }
}
