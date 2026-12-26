package com.dyapp

import androidx.activity.compose.LocalActivity
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.staticCompositionLocalOf

internal fun interface DeviceOwnerPrompt {
    fun show(onSuccess: () -> Unit, onFailure: () -> Unit)
}

internal val LocalDeviceOwnerPrompt = staticCompositionLocalOf<DeviceOwnerPrompt?> { null }

/** One prompt admission and callback lifetime for a single Compose owner. */
internal class DeviceOwnerAuthentication(private val prompt: DeviceOwnerPrompt) {
    var pending by mutableStateOf(false)
        private set
    private var disposed = false

    fun authenticate(commit: () -> Unit) {
        if (disposed || pending) return
        pending = true
        prompt.show(
            {
                if (!disposed) {
                    pending = false
                    commit()
                }
            },
            {
                if (!disposed) pending = false
            },
        )
    }

    fun dispose() {
        disposed = true
        pending = false
    }
}

@Composable
internal fun rememberDeviceOwnerAuth(): DeviceOwnerAuthentication {
    val supplied = LocalDeviceOwnerPrompt.current
    val activity = LocalActivity.current
    val authentication = remember(supplied, activity) {
        DeviceOwnerAuthentication(
            supplied ?: DeviceOwnerPrompt { onSuccess, onFailure ->
                if (activity == null) {
                    onFailure()
                } else {
                    activity.confirmDeviceCredential(false, onFailure, onSuccess)
                }
            }
        )
    }
    DisposableEffect(authentication) { onDispose { authentication.dispose() } }
    return authentication
}
