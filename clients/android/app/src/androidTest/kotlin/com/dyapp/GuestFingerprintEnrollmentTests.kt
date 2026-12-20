package com.dyapp

import android.content.Intent
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Assume.assumeTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TestName

private const val SETTINGS = "com.android.settings"
private const val PROGRESS_BAR = "fingerprint_progress_bar"
private const val ENROLLED = "fingerprint_in_app_indicator"
private const val MAX_SENSOR_INPUTS = 12

/** Enrols the disposable emulator sensor through Android Settings. */
class GuestFingerprintEnrollmentTests {
    @get:Rule
    val method = TestName()

    private val progress = OwnerVisualProgress("com.dyapp.GuestFingerprintEnrollmentTests", method)

    @Test
    fun enrollEmulatedFingerprintThroughSettings() {
        val pin = InstrumentationRegistry.getArguments().getString("systemAppLockPin")
        assumeTrue("Requires the dedicated system app-lock guest", pin != null)
        requireNotNull(pin)
        val context = InstrumentationRegistry.getInstrumentation().targetContext
        check(context.biometrics() == Biometrics.NOT_ENROLLED) { "Guest already has a fingerprint" }

        val resources = context.packageManager.getResourcesForApplication(SETTINGS)
        val agreement = resources.getIdentifier(
            "security_settings_fingerprint_enroll_introduction_agree",
            "string",
            SETTINGS,
        )
        check(agreement != 0) { "Android Settings fingerprint agreement resource is missing" }
        AppLockSystemPrompt(SETTINGS).use { settings ->
            context.startActivity(
                Intent("android.settings.FINGERPRINT_ENROLL").addFlags(Intent.FLAG_ACTIVITY_NEW_TASK),
            )
            settings.enterPin(pin, "password_entry")
            settings.clickText(resources.getString(agreement))
            settings.awaitNode("fingerprint_sensor_location_animation")
            progress.completed()
            settings.awaitNode(PROGRESS_BAR)
            finishEnrollment(settings)
        }
        check(context.biometrics() == Biometrics.READY) { "Strong fingerprint enrollment did not complete" }
    }

    private fun finishEnrollment(settings: AppLockSystemPrompt) {
        repeat(MAX_SENSOR_INPUTS) {
            if (settings.node(ENROLLED) != null) return
            val previous = settings.node(PROGRESS_BAR)?.rangeInfo?.current
            progress.completed()
            settings.await("fingerprint enrollment progress") {
                val current = settings.node(PROGRESS_BAR)?.rangeInfo?.current
                settings.node(ENROLLED) != null || current != null && current != previous
            }
        }
        error("Fingerprint Settings did not finish enrollment")
    }
}
