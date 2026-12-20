package com.dyapp

import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.hasTestTag
import androidx.compose.ui.test.junit4.v2.createAndroidComposeRule
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.performClick
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Assume.assumeTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.RuleChain
import org.junit.rules.TestName

/** Runs in the disposable CI guest after the host enrolls its test fingerprint and device PIN. */
class SystemAppLockTests {
    private val compose = createAndroidComposeRule<MainActivity>()

    @get:Rule
    val rules: RuleChain = RuleChain.outerRule(lockChoice(skipped = true)).around(compose)

    @get:Rule
    val method = TestName()

    private val progress = OwnerVisualProgress("com.dyapp.SystemAppLockTests", method)
    private val store = AppLockStore.onDevice(
        InstrumentationRegistry.getInstrumentation().targetContext.noBackupFilesDir,
    )

    @Test
    fun nativePromptKeepsContentLockedUntilAndroidAuthenticates() {
        val pin = InstrumentationRegistry.getArguments().getString("systemAppLockPin")
        assumeTrue("Requires the dedicated system app-lock guest", pin != null)
        requireNotNull(pin)
        val owner = compose.shownPeerId()
        check(compose.activity.biometrics() == Biometrics.READY) { "Guest fingerprint was not enrolled" }
        store.useBiometric(afterDeviceCredential = true)
        try {
            AppLockSystemPrompt().use { prompt ->
                checkFingerprint(prompt, owner)
                checkCredential(prompt, pin, owner)
            }
        } finally {
            store.resetAfterDeviceCredential(null)
        }
    }

    private fun checkFingerprint(prompt: AppLockSystemPrompt, owner: String) {
        openPrompt(prompt)
        val indicator = prompt.text("indicator")
        progress.completed()
        prompt.awaitTextChange("indicator", indicator)
        prompt.back()
        awaitLocked()

        openPrompt(prompt)
        progress.completed()
        check(compose.shownPeerId() == owner) { "Fingerprint changed the selected identity" }
    }

    private fun checkCredential(prompt: AppLockSystemPrompt, pin: String, owner: String) {
        openPrompt(prompt)
        prompt.click("button_use_credential")
        val error = prompt.text("error")
        prompt.enterPin(pin.reversed())
        prompt.awaitTextChange("error", error)
        prompt.enterPin(pin)
        check(compose.shownPeerId() == owner) { "Device PIN changed the selected identity" }
    }

    private fun openPrompt(prompt: AppLockSystemPrompt) {
        compose.activityRule.scenario.recreate()
        awaitLocked()
        compose.onNodeWithTag("lock-device").performClick()
        prompt.awaitNode("button_use_credential")
    }

    private fun awaitLocked() {
        compose.awaitNode(hasTestTag("app-locked")).assertIsDisplayed()
        compose.onNodeWithTag("app-ready").assertDoesNotExist()
        compose.onNodeWithTag("peer-id").assertDoesNotExist()
    }
}
