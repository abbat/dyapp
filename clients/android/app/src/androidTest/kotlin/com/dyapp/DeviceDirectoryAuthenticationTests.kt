package com.dyapp

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.Modifier
import androidx.compose.ui.test.assertIsEnabled
import androidx.compose.ui.test.hasTestTag
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test

class DeviceDirectoryAuthenticationTests {
    @get:Rule
    val compose = createComposeRule()
    private val authentication = DeviceOwnerAuthenticationFixture()

    @Test
    fun refusedAuthenticationKeepsTheExactRevocationTargetRecoverable() {
        val fixture = DeviceDirectoryFixture()
        authentication.automatic = false
        try {
            show(fixture)
            compose.awaitNode(hasTestTag("device-disconnect-2")).performScrollTo().performClick()
            compose.awaitNode(hasTestTag("disconnect-dialog"))
            compose.onNodeWithTag("disconnect-confirm").performClick()
            assertEquals(0, fixture.writeCount.get())
            compose.runOnIdle { authentication.refuse() }
            compose.waitForIdle()
            compose.onNodeWithTag("disconnect-confirm").assertIsEnabled()
            authentication.automatic = true
            compose.onNodeWithTag("disconnect-confirm").performClick()
            compose.awaitSnapshot(fixture.session.state, 5_000, "approved revocation") {
                !it.busy && it.completion != null
            }
            assertEquals(1, fixture.writeCount.get())
            assertEquals(2, authentication.requests.get())
        } finally {
            runBlocking { fixture.close() }
        }
    }

    private fun show(fixture: DeviceDirectoryFixture) {
        compose.setContent {
            CompositionLocalProvider(LocalDeviceOwnerPrompt provides authentication.prompt) {
                MaterialTheme {
                    Column(Modifier.verticalScroll(rememberScrollState())) {
                        DeviceDirectoryScreen(fixture.session)
                    }
                }
            }
        }
    }
}
