package com.dyapp

import android.content.Intent
import androidx.core.net.toUri
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Test

class LauncherIntentTests {
    @Test
    fun onlyLauncherResolvesToTheApp() {
        val context = InstrumentationRegistry.getInstrumentation().targetContext
        assertNotNull(context.packageManager.getLaunchIntentForPackage(context.packageName))

        val profile = Intent(Intent.ACTION_VIEW, "dyapp://profile/example".toUri())
            .addCategory(Intent.CATEGORY_BROWSABLE)
        val share = Intent(Intent.ACTION_SEND).setType("text/plain")
        for (intent in listOf(profile, share)) {
            // The target app always has visibility into its own package.
            @Suppress("QueryPermissionsNeeded")
            val resolved = intent.setPackage(context.packageName).resolveActivity(context.packageManager)
            assertNull(resolved)
        }
    }
}
