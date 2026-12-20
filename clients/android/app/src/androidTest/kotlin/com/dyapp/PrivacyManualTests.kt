package com.dyapp

import android.content.res.Configuration
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.platform.LocalUriHandler
import androidx.compose.ui.platform.UriHandler
import androidx.compose.ui.test.assertTextEquals
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.performClick
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import java.util.Locale

class PrivacyManualTests {
    @get:Rule
    val compose = createComposeRule()

    @Test
    fun opensTheEnglishManual() = checkLink("en", "Your privacy in dyapp", "privacy.md")

    @Test
    fun opensTheRussianManual() = checkLink(
        "ru",
        "\u0412\u0430\u0448\u0430 \u043f\u0440\u0438\u0432\u0430\u0442\u043d\u043e\u0441\u0442\u044c \u0432 dyapp",
        "privacy.ru.md"
    )

    @Test
    fun unsupportedLanguageFallsBackToEnglish() = checkLink("fr", "Your privacy in dyapp", "privacy.md")

    private fun checkLink(language: String, label: String, manual: String) {
        val base = InstrumentationRegistry.getInstrumentation().targetContext
        val configuration = Configuration(base.resources.configuration).apply {
            setLocale(Locale.forLanguageTag(language))
        }
        val context = base.createConfigurationContext(configuration)
        val opened = mutableListOf<String>()
        val browser = object : UriHandler {
            override fun openUri(uri: String) {
                opened.add(uri)
            }
        }
        compose.setContent {
            LocalizedTestContext(context, 1f) {
                CompositionLocalProvider(LocalUriHandler provides browser) {
                    PrivacyManualLink()
                }
            }
        }
        val link = compose.onNodeWithTag("settings-privacy-manual").assertTextEquals(label)
        compose.runOnIdle { assertEquals(emptyList<String>(), opened) }
        link.performClick()
        compose.runOnIdle {
            assertEquals(listOf("https://github.com/abbat/dyapp/blob/main/docs/manuals/$manual"), opened)
        }
    }
}
