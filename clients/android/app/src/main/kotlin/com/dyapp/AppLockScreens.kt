package com.dyapp

import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.material3.Button
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import kotlinx.coroutines.launch
import uniffi.dyapp.AppPinConfirmation
import uniffi.dyapp.appPinConfirmation
import uniffi.dyapp.appPinReady

internal fun pinRejection(pin: String, repeat: String) = when (appPinConfirmation(pin, repeat)) {
    AppPinConfirmation.INCOMPLETE -> R.string.lock_pin_short
    AppPinConfirmation.MISMATCH -> R.string.lock_pin_mismatch
    AppPinConfirmation.READY -> null
}

/**
 * First launch: Skip, enrol a PIN, or use device biometrics. Both need a device screen lock, the
 * recovery method, so without one the options are explained in place. [onEnroll] runs the KDF
 * off the UI thread.
 */
@PrototypeKey("lock-setup")
@Composable
fun SetupScreen(device: DeviceLock, onSkip: suspend () -> Boolean, onEnroll: suspend (String) -> Boolean) {
    val scope = rememberCoroutineScope()
    val pinState = remember { mutableStateOf("") }
    val repeatState = remember { mutableStateOf("") }
    var pin by pinState
    val submission = remember(scope) { AppLockSetupSubmission(scope) }
    val editable = device.secure && !submission.busy
    val submit: () -> Unit = {
        if (!submission.busy) {
            val chosen = pin
            submission.error = pinRejection(chosen, repeatState.value)
            pin = ""
            repeatState.value = ""
            if (submission.error == null) submission.start(R.string.lock_enroll_failed) { onEnroll(chosen) }
        }
    }
    val skip = { submission.start(R.string.lock_skip_failed, onSkip) }
    Page(actions = {
        SetupActions(device, submission, submit.takeIf { editable && pin.isNotEmpty() }, skip)
    }) {
        SetupIntro(device.secure)
        NewPinFields(pinState, repeatState, R.string.lock_pin, editable)
        submission.error?.let { ErrorText(it) }
    }
}

@Composable
private fun SetupActions(
    device: DeviceLock,
    submission: AppLockSetupSubmission,
    onSet: (() -> Unit)?,
    onSkip: () -> Unit,
) {
    SetPinButton("lock-set", R.string.lock_set, onSet)
    BiometricOption(device, !submission.busy) {
        submission.start(R.string.lock_enable_biometric_failed, device.onBiometric)
    }
    TextButton(
        onClick = onSkip,
        Modifier.fillMaxWidth().testTag("lock-skip").applicationClick(onSkip),
        enabled = !submission.busy
    ) {
        Text(stringResource(R.string.lock_skip))
    }
}

@Composable
private fun SetupIntro(deviceSecure: Boolean) {
    Icon(painterResource(R.drawable.ic_lock), contentDescription = null)
    PageTitle(R.string.lock_setup_title, Modifier.testTag("lock-setup"))
    Text(stringResource(R.string.lock_setup_body))
    if (deviceSecure) Caption(stringResource(R.string.lock_recovery)) else NoScreenLockText()
}

/**
 * The only surface while locked: no profile, message or Peer ID is composed. [onAttempt] runs
 * the KDF off the UI thread and returns null when the record cannot be checked.
 * [onDeviceCredential] opens the OS screen-lock check, which also recovers a forgotten PIN.
 */
@PrototypeKey("lock-unlock")
@Composable
fun UnlockScreen(deviceSecure: Boolean, onAttempt: suspend (String) -> PinAttempt?, onDeviceCredential: () -> Unit) {
    val scope = rememberCoroutineScope()
    val pinState = remember { mutableStateOf("") }
    var busy by remember { mutableStateOf(false) }
    var error by remember { mutableStateOf<Int?>(null) }
    var gated by remember { mutableStateOf(false) }
    val submit: () -> Unit = {
        val entered = pinState.value.also { pinState.value = "" }
        busy = true
        scope.launch {
            val result = onAttempt(entered)
            gated = result == PinAttempt.DEVICE_CREDENTIAL_REQUIRED
            error = attemptError(result)
            busy = false
        }
    }
    Page(actions = {
        if (!gated) UnlockButton(submit.takeIf { !busy && appPinReady(pinState.value) })
        // Once gated, the device screen lock is the only way in.
        DeviceCredentialButton(deviceSecure, R.string.lock_use_device_credential, gated, onDeviceCredential)
    }) {
        PageTitle(R.string.lock_unlock_title, Modifier.testTag(LOCKED_TAG))
        if (gated) {
            DeviceCredentialText()
        } else {
            PinField(pinState, R.string.lock_pin, "pin-unlock", !busy)
            error?.let { ErrorText(it) }
        }
    }
}

private const val LOCKED_TAG = "app-locked"

/** The locked surface in biometric mode: [onUnlock] opens BiometricPrompt with the OS credential fallback. */
@Composable
@PrototypeKey("lock-biometric-unlock")
fun BiometricUnlockScreen(deviceSecure: Boolean, onUnlock: () -> Unit) = Page(actions = {
    DeviceCredentialButton(deviceSecure, R.string.lock_use_biometric, primary = true, onUnlock)
}) {
    PageTitle(R.string.app_locked, Modifier.testTag(LOCKED_TAG))
}

@Composable
private fun UnlockButton(onUnlock: (() -> Unit)?) {
    // A null action shows the button disabled.
    Button({ onUnlock?.invoke() }, Modifier.fillMaxWidth().testTag("lock-unlock"), onUnlock != null) {
        Text(stringResource(R.string.lock_unlock))
    }
}

internal fun attemptError(result: PinAttempt?) = when (result) {
    PinAttempt.UNLOCKED, PinAttempt.DEVICE_CREDENTIAL_REQUIRED -> null
    PinAttempt.WRONG -> R.string.lock_pin_wrong
    null -> R.string.lock_failed
}
