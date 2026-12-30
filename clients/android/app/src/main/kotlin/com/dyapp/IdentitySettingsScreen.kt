package com.dyapp

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalUriHandler
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp

/**
 * Six Settings categories preserve native panels and separate destructive collection actions.
 * Add changes the active slot through [actions]; the lock row uses [lockMode].
 * Switching and the network remain in the shell; detail pages provide their own back route.
 */
@Composable
@PrototypeKey("settings")
internal fun IdentitySettingsScreen(
    slots: Slots,
    active: Opened.Ready,
    lockMode: LockMode,
    actions: IdentitySettingsActions
) {
    val fallback = rememberSettingsPane(active.slot.id)
    val route = LocalSettingsPane.current ?: fallback
    SettingsFrame(route) { pane ->
        when (pane) {
            SettingsPane.APPEARANCE -> AppearanceCard()
            SettingsPane.PRIVACY -> PrivacySettings(active, route)
            SettingsPane.NOTIFICATIONS -> NoticeCard(active)
            SettingsPane.PHOTOS -> PhotoSettings(active)
            SettingsPane.ACCOUNT -> AccountSettings(active, lockMode, route, actions.lock)
            SettingsPane.ABOUT -> AboutWithDiagnostics(active)
            else -> SettingsCollection(route, slots, active, actions.act)
        }
    }
}

@Composable
@PrototypeKey("settings-about")
private fun AboutWithDiagnostics(active: Opened.Ready) {
    AboutSettings()
    ClientDiagnostics(active)
}

@Composable
@PrototypeKey("settings-photos")
private fun PhotoSettings(active: Opened.Ready) {
    PhotoDownloadCard(active)
    MediaCacheCard(active)
    SavedStickerManagerButton()
}

@Composable
private fun SettingsCollection(
    route: androidx.compose.runtime.MutableState<SettingsPane>,
    slots: Slots,
    active: Opened.Ready,
    act: (() -> Opened) -> Unit
) {
    when (route.value) {
        SettingsPane.IDENTITIES -> IdentityCollection(slots, active, act)
        SettingsPane.DEVICES -> DeviceDirectoryScreen(active)
        SettingsPane.RECEIVE -> LinkReceiveScreen(
            LinkReceiveSource(active),
            LinkReceiveNavigation(
                { route.value = SettingsPane.ACCOUNT },
                {
                    route.value = SettingsPane.ACCOUNT
                    act(slots::open)
                },
                { route.value = SettingsPane.IDENTITIES }
            )
        )
        SettingsPane.BLOCKED -> BlockedCard(active)
        SettingsPane.PASSED -> PassedCard(active)
        SettingsPane.VIEWS -> ReceivedProfileViews(active)
        else -> Unit
    }
}

@Composable
@PrototypeKey("settings-privacy")
private fun PrivacySettings(active: Opened.Ready, route: androidx.compose.runtime.MutableState<SettingsPane>) {
    PrivacyPreferenceRow(active, PrivacyPreferenceKind.VIEWS)
    SettingsLink(SettingsPane.VIEWS, route)
    ReadReceiptsRow(active)
    PrivacyPreferenceRow(active, PrivacyPreferenceKind.TYPING)
    PresenceCard(active)
    SettingsLink(SettingsPane.BLOCKED, route)
    SettingsLink(SettingsPane.PASSED, route)
    ScreenshotProtectionRow()
    PrivacyManualLink()
}

@Composable
internal fun PrivacyManualLink() {
    val browser = LocalUriHandler.current
    val manual = if (LocalConfiguration.current.locales[0].language == "ru") "privacy.ru.md" else "privacy.md"
    TextButton(
        onClick = { browser.openUri("https://github.com/abbat/dyapp/blob/main/docs/manuals/$manual") },
        modifier = Modifier.testTag("settings-privacy-manual")
    ) {
        Text(stringResource(R.string.settings_privacy_manual))
    }
}

@Composable
@PrototypeKey("settings-account")
private fun AccountSettings(
    active: Opened.Ready,
    mode: LockMode,
    route: androidx.compose.runtime.MutableState<SettingsPane>,
    onLock: () -> Unit
) {
    SettingsLink(SettingsPane.IDENTITIES, route)
    DeviceDirectoryMenu(active, route)
    SettingsLink(SettingsPane.RECEIVE, route)
    LockRow(mode, onLock)
}

@Composable
private fun AboutSettings() {
    UpdatesCard()
    Caption(stringResource(R.string.settings_version, BuildConfig.VERSION_NAME))
    ReportProblemLink()
}

@Composable
internal fun ReportProblemLink() {
    val browser = LocalUriHandler.current
    TextButton(
        onClick = { browser.openUri("https://github.com/abbat/dyapp/issues/new/choose") },
        modifier = Modifier.testTag("settings-report-problem")
    ) {
        Text(stringResource(R.string.settings_report_problem))
    }
}

@Composable
private fun LockRow(mode: LockMode, onClick: () -> Unit) = Surface(
    onClick = onClick,
    modifier = Modifier.fillMaxWidth().testTag("lock-settings"),
    shape = RoundedCornerShape(Spacing.regular),
    color = MaterialTheme.colorScheme.surfaceContainer,
) {
    Row(Modifier.padding(Spacing.spacious), Arrangement.spacedBy(Spacing.spacious), Alignment.CenterVertically) {
        Icon(painterResource(R.drawable.ic_lock), contentDescription = null, Modifier.size(24.dp))
        Column {
            Text(stringResource(R.string.lock_settings), fontWeight = FontWeight.Bold)
            Caption(stringResource(lockModeText(mode)))
        }
    }
}
