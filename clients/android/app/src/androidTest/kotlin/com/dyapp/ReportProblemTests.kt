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

class ReportProblemTests {
    @get:Rule
    val compose = createComposeRule()

    @Test
    fun opensTheIssueFormFromTheEnglishAction() = checkLink("en", "Report a problem")

    @Test
    fun opensTheIssueFormFromTheRussianAction() = checkLink(
        "ru",
        "\u0421\u043e\u043e\u0431\u0449\u0438\u0442\u044c \u043e " +
            "\u043f\u0440\u043e\u0431\u043b\u0435\u043c\u0435"
    )

    private fun checkLink(language: String, label: String) {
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
                    ReportProblemLink()
                }
            }
        }
        compose.onNodeWithTag("settings-report-problem").assertTextEquals(label).performClick()
        compose.runOnIdle {
            assertEquals(listOf("https://github.com/abbat/dyapp/issues/new/choose"), opened)
        }
    }
}
