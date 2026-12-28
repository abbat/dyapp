package com.dyapp

import android.content.Context
import android.content.res.Configuration
import androidx.compose.runtime.mutableStateOf
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.assert
import androidx.compose.ui.test.assertHeightIsEqualTo
import androidx.compose.ui.test.assertWidthIsEqualTo
import androidx.compose.ui.test.getUnclippedBoundsInRoot
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.unit.dp
import androidx.test.platform.app.InstrumentationRegistry
import com.dyapp.ui.theme.DYAppTheme
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import java.util.Locale

class SettingsIconTests {
    @get:Rule
    val compose = createComposeRule()

    private val route = mutableStateOf(SettingsPane.ROOT)

    @Test
    fun categoryAndHeadingIconsMatchAtEveryLocaleAndScale() {
        for (language in listOf("en", "ru")) {
            for (scale in listOf(1f, 2f)) {
                val context = show(language, scale)
                for ((pane, drawable) in expectedIcons()) {
                    checkIcon(pane, "settings-link-icon-" + pane.tag, drawable, context)
                    compose.onNodeWithTag("open-" + pane.tag).performClick()
                    checkIcon(pane, "settings-title-icon-" + pane.tag, drawable, context)
                    compose.onNodeWithTag("settings-back")
                        .assertWidthIsEqualTo(48.dp)
                        .assertHeightIsEqualTo(48.dp)
                        .performClick()
                }
            }
        }
    }

    private fun checkIcon(pane: SettingsPane, tag: String, drawable: Int, context: Context) {
        val icon = compose.onNodeWithTag(tag, useUnmergedTree = true)
        icon.assert(SemanticsMatcher.expectValue(settingsIconKey, drawable))
        icon.assert(
            SemanticsMatcher("decorative") { node ->
                androidx.compose.ui.semantics.SemanticsProperties.ContentDescription !in node.config
            }
        )
        val iconBounds = icon.getUnclippedBoundsInRoot()
        val textBounds = compose.onNodeWithText(
            context.getString(pane.title),
            useUnmergedTree = true,
        ).getUnclippedBoundsInRoot()
        assertTrue(iconBounds.left < textBounds.left)
        assertTrue(iconBounds.right <= textBounds.left)
    }

    private fun show(language: String, scale: Float): Context {
        route.value = SettingsPane.ROOT
        val base = InstrumentationRegistry.getInstrumentation().targetContext
        val configuration = Configuration(base.resources.configuration).apply {
            setLocale(Locale.forLanguageTag(language))
        }
        val context = base.createConfigurationContext(configuration)
        compose.setContent {
            LocalizedTestContext(context, scale) {
                DYAppTheme(darkTheme = true) { SettingsFrame(route) {} }
            }
        }
        return context
    }

    private fun expectedIcons() = listOf(
        SettingsPane.ACCOUNT to R.drawable.ic_nav_profile,
        SettingsPane.APPEARANCE to R.drawable.ic_palette,
        SettingsPane.PRIVACY to R.drawable.ic_shield,
        SettingsPane.NOTIFICATIONS to R.drawable.ic_bell,
        SettingsPane.PHOTOS to R.drawable.ic_photo,
        SettingsPane.ABOUT to R.drawable.ic_info,
    )
}
