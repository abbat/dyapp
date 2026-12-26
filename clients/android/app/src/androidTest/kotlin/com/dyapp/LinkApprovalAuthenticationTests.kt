package com.dyapp

import androidx.compose.ui.test.assertIsEnabled
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.performClick
import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test

class LinkApprovalAuthenticationTests {
    @get:Rule
    val compose = createComposeRule()

    @Test
    fun refusedAuthenticationDoesNotSendAndLaterApprovalPromptsAgain() {
        val fixture = LinkApprovalUIFixture(compose)
        fixture.authentication.automatic = false
        try {
            fixture.show()
            fixture.enterCode()
            assertEquals(0, fixture.authentication.requests.get())
            compose.onNodeWithTag("owner-send").performClick()
            assertEquals(1, fixture.authentication.requests.get())
            assertEquals(0, fixture.original.sent.get())
            compose.runOnIdle { fixture.authentication.refuse() }
            compose.waitForIdle()
            compose.onNodeWithTag("owner-send").assertIsEnabled()
            assertEquals(0, fixture.original.sent.get())
            fixture.authentication.automatic = true
            compose.onNodeWithTag("owner-send").performClick()
            compose.awaitSnapshot(fixture.original.session.state, 5_000, "approved owner send") {
                !it.busy && it.delivery?.result?.isSuccess == true
            }
            assertEquals(2, fixture.authentication.requests.get())
            assertEquals(1, fixture.original.sent.get())
        } finally {
            runBlocking { fixture.original.close() }
        }
    }

    @Test
    fun successForAReplacedOwnerCannotAuthorizeItsRetiredSession() {
        val fixture = LinkApprovalUIFixture(compose)
        fixture.authentication.automatic = false
        try {
            fixture.show()
            fixture.enterCode()
            compose.onNodeWithTag("owner-send").performClick()
            fixture.replaceOwner()
            compose.runOnIdle { fixture.authentication.succeed() }
            assertEquals(0, fixture.original.sent.get())
            assertEquals(0, fixture.successor.sent.get())
            assertEquals(1, fixture.authentication.requests.get())
        } finally {
            runBlocking {
                fixture.original.close()
                fixture.successor.close()
            }
        }
    }
}
