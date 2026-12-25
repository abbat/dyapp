package com.dyapp

import android.annotation.SuppressLint
import android.app.Activity
import android.content.Context
import android.content.res.Configuration
import androidx.activity.compose.LocalActivity
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.material3.RadioButton
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.unit.dp
import androidx.core.content.edit
import java.util.Locale

internal const val APPEARANCE_STORE = "appearance"
private const val THEME = "theme"
private const val LANGUAGE = "language"

internal enum class ThemeChoice(val label: Int) {
    SYSTEM(R.string.settings_follow_system),
    LIGHT(R.string.settings_theme_light),
    DARK(R.string.settings_theme_dark),
}

// Compose state, so picking a theme recolours the app without a relaunch.
private val chosenTheme = mutableStateOf(ThemeChoice.SYSTEM)

// The section a language relaunch returns to.
private var relaunchTarget: StartTarget? = null

private val Context.appearance get() = getSharedPreferences(APPEARANCE_STORE, Context.MODE_PRIVATE)

internal fun android.content.SharedPreferences.appearanceString(key: String): String? =
    try {
        getString(key, null)
    } catch (_: ClassCastException) {
        null
    }

private fun Context.savedLanguage() =
    selectedLanguage(appearance.appearanceString(LANGUAGE), packagedLanguages())

/** Reads the saved theme into the state the app colours follow. */
internal fun Context.loadTheme() {
    chosenTheme.value =
        ThemeChoice.values().find { it.name == appearance.appearanceString(THEME) } ?: ThemeChoice.SYSTEM
}

@Composable
internal fun chosenDarkTheme() = when (chosenTheme.value) {
    ThemeChoice.SYSTEM -> isSystemInDarkTheme()
    ThemeChoice.LIGHT -> false
    ThemeChoice.DARK -> true
}

/** This context in the saved language; following the system leaves it as it is. */
// The app bundle ships every language: app/build.gradle disables language splits.
@SuppressLint("AppBundleLocaleChanges")
internal fun Context.inChosenLanguage(): Context {
    val language = savedLanguage()
    if (language == null) return this
    val config = Configuration(resources.configuration)
    config.setLocale(Locale.forLanguageTag(language))
    return createConfigurationContext(config)
}

/** The section to open after a language relaunch, once. */
internal fun takeRelaunchTarget() = relaunchTarget.also { relaunchTarget = null }

// Resources are fixed when the activity attaches, so a new language needs a new activity.
private fun Activity.pickLanguage(language: String?) {
    appearance.edit { putString(LANGUAGE, language ?: "SYSTEM") }
    relaunchTarget = StartTarget.SETTINGS
    recreate()
}

/** The Settings card with the theme and the language; both apply to the whole app. */
@Composable
@PrototypeKey("settings-appearance")
internal fun AppearanceCard() {
    // Activity ownership survives the localized window's ContextWrapper chain.
    val activity = checkNotNull(LocalActivity.current)
    val languages = remember(activity) { activity.packagedLanguages() }
    val language = selectedLanguage(activity.appearance.appearanceString(LANGUAGE), languages)
    val options = listOf(LanguageOption(null, stringResource(R.string.settings_follow_system))) +
        languages.map { LanguageOption(it, languageName(it)) }
    FormCard {
        CardTitle(R.string.settings_appearance)
        Column(Modifier.selectableGroup().testTag(THEME)) {
            Text(stringResource(R.string.settings_theme))
            ThemeChoice.values().forEach { choice ->
                ChoiceRow("theme-${choice.name.lowercase()}", choice.label, choice == chosenTheme.value) {
                    activity.appearance.edit { putString(THEME, choice.name) }
                    chosenTheme.value = choice
                }
            }
        }
        LanguagePicker(activity, language, options, activity::pickLanguage)
    }
}

/** One radio row of a [selectableGroup]; the whole row picks. */
@Composable
@Suppress("LongParameterList") // A radio row needs its tag, label, both states and the pick.
internal fun ChoiceRow(tag: String, label: Int, selected: Boolean, enabled: Boolean = true, onPick: () -> Unit) = Row(
    Modifier.fillMaxWidth().heightIn(min = 48.dp).testTag(tag).applicationClick(onPick)
        .selectable(selected, enabled = enabled, role = Role.RadioButton, onClick = onPick)
        .padding(vertical = Spacing.compact),
    Arrangement.spacedBy(Spacing.regular),
    Alignment.CenterVertically
) {
    RadioButton(selected, onClick = null, enabled = enabled)
    Text(stringResource(label))
}
