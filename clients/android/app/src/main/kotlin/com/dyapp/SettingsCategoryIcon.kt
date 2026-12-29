package com.dyapp

import androidx.compose.material3.Icon
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.SemanticsPropertyKey
import androidx.compose.ui.semantics.semantics

internal val settingsIconKey = SemanticsPropertyKey<Int>("SettingsIcon")

private val SettingsPane.icon: Int?
    get() = when (this) {
        SettingsPane.ACCOUNT -> R.drawable.ic_nav_profile
        SettingsPane.APPEARANCE -> R.drawable.ic_palette
        SettingsPane.PRIVACY -> R.drawable.ic_shield
        SettingsPane.NOTIFICATIONS -> R.drawable.ic_bell
        SettingsPane.PHOTOS -> R.drawable.ic_photo
        SettingsPane.ABOUT -> R.drawable.ic_info
        else -> null
    }

@Composable
internal fun SettingsCategoryIcon(pane: SettingsPane, tag: String) {
    val icon = pane.icon ?: return
    Icon(
        painterResource(icon),
        contentDescription = null,
        modifier = Modifier.testTag(tag).semantics { this[settingsIconKey] = icon },
    )
}
