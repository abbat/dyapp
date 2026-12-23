package com.dyapp

import android.content.res.Configuration
import androidx.compose.material3.MaterialTheme
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.assertTextEquals
import androidx.compose.ui.test.hasTestTag
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Rule
import org.junit.Test
import java.io.File
import java.util.Locale

class WizardIdentityTests {
    @get:Rule
    val compose = createComposeRule()

    @Test
    fun theStepExplainsTheKeyAndAsksBeforeCreating() {
        var created = 0
        compose.setContent { WizardIdentity { created++ } }
        compose.onNodeWithTag("key-store").assertIsDisplayed()
        compose.onNodeWithTag("no-backup").assertIsDisplayed()
        check(created == 0) { "The step created an identity before it was asked to" }
        compose.onNodeWithTag("create-identity").performScrollTo().performClick()
        check(created == 1) { "Create identity did not run once" }
    }

    @Test
    fun englishStorageFailureNamesTheLocalId() =
        verifyStorageFailure("en", "Couldn\u2019t open your ID")

    @Test
    fun russianStorageFailureNamesTheLocalId() =
        verifyStorageFailure(
            "ru",
            "\u041d\u0435 \u0443\u0434\u0430\u043b\u043e\u0441\u044c" +
                " \u043e\u0442\u043a\u0440\u044b\u0442\u044c \u0432\u0430\u0448 ID"
        )

    private fun verifyStorageFailure(language: String, heading: String) {
        val base = InstrumentationRegistry.getInstrumentation().targetContext
        val configuration = Configuration(base.resources.configuration).apply {
            setLocale(Locale.forLanguageTag(language))
        }
        val localized = base.createConfigurationContext(configuration)
        val slots = Slots(File(base.cacheDir, "wizard-storage-error"))
        compose.setContent {
            LocalizedTestContext(localized) {
                MaterialTheme {
                    StartColumn(Shown(null), slots, {}, {})
                }
            }
        }
        compose.awaitNode(hasTestTag(APP_READY_TAG)).assertTextEquals(heading)
        compose.onNodeWithText(localized.getString(R.string.storage_error)).assertIsDisplayed()
    }

    @Test
    fun aFreshInstallCreatesNothingAndAFailureIsNotASetup() {
        val cache = InstrumentationRegistry.getInstrumentation().targetContext.cacheDir
        val root = File(cache, "wizard-identity-test")
        try {
            val slots = Slots(root)
            check(RustBridge.show(slots, slots::open).opened == Opened.Setup) { "No identity step" }
            check(slots.list().isEmpty()) { "An identity appeared without confirmation" }
            val failed = RustBridge.show(slots) { error("expected by the test") }
            check(failed.opened == null) { "A failure did not reach the storage error" }
        } finally {
            root.deleteRecursively()
        }
    }
}
