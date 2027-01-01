package com.dyapp

import android.app.Activity
import android.content.Context
import android.os.Build
import android.view.WindowManager
import androidx.activity.compose.LocalActivity
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.selection.toggleable
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.unit.dp
import androidx.core.content.edit

private const val PRIVACY_STORE = "privacy"
private const val SCREENSHOT_PROTECTION = "screenshot-protection"

internal fun Context.screenshotProtection(): Boolean =
    getSharedPreferences(PRIVACY_STORE, Context.MODE_PRIVATE)
        .getBoolean(SCREENSHOT_PROTECTION, false)

internal data class SnapshotPolicy(val recentsEnabled: Boolean, val secure: Boolean)

internal fun snapshotPolicy(hidden: Boolean, screenshotsBlocked: Boolean, sdkInt: Int) = SnapshotPolicy(
    recentsEnabled = false,
    secure = if (sdkInt >= Build.VERSION_CODES.TIRAMISU) hidden || screenshotsBlocked else true,
)

internal fun Activity.obscureSnapshot(hidden: Boolean, screenshotsBlocked: Boolean) {
    val policy = snapshotPolicy(hidden, screenshotsBlocked, Build.VERSION.SDK_INT)
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
        setRecentsScreenshotEnabled(policy.recentsEnabled)
    }
    if (policy.secure) {
        window.addFlags(WindowManager.LayoutParams.FLAG_SECURE)
    } else {
        window.clearFlags(WindowManager.LayoutParams.FLAG_SECURE)
    }
}

internal fun Context.saveScreenshotProtection(enabled: Boolean) {
    getSharedPreferences(PRIVACY_STORE, Context.MODE_PRIVATE).edit {
        putBoolean(SCREENSHOT_PROTECTION, enabled)
    }
}

internal fun MainActivity.setScreenshotProtection(enabled: Boolean) {
    if (blockScreenshots == enabled) return
    blockScreenshots = enabled
    saveScreenshotProtection(enabled)
    obscureSnapshot(snapshotObscured, enabled)
}

@Composable
internal fun ScreenshotProtectionRow() {
    val activity = checkNotNull(LocalActivity.current as? MainActivity)
    var enabled by remember(activity) { mutableStateOf(activity.screenshotProtection()) }
    val change = { value: Boolean ->
        enabled = value
        activity.setScreenshotProtection(value)
    }
    Row(
        Modifier.fillMaxWidth().heightIn(min = 48.dp).testTag(SCREENSHOT_PROTECTION)
            .applicationClick { change(!enabled) }
            .toggleable(enabled, role = Role.Switch, onValueChange = change),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(stringResource(R.string.privacy_screenshots), Modifier.weight(1f))
        Switch(enabled, onCheckedChange = null)
    }
    Caption(stringResource(R.string.privacy_screenshots_hint))
}
