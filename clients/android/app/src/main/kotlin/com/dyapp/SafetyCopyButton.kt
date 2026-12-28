package com.dyapp

import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.os.Handler
import android.os.Looper
import android.os.PersistableBundle
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.res.stringResource
import java.util.UUID

private const val SAFETY_CLIP_KEY = "com.dyapp.safety_copy"
private const val COPY_TAG = "safety-copy"
private const val SAFETY_CLIP_MS = 60_000L

// Android's documented equivalent of the API 33 field also works on API 31 and 32.
private const val SENSITIVE_CLIP_KEY = "android.content.extra.IS_SENSITIVE"

@Composable
internal fun SafetyCopyButton(
    number: String,
    scheduleExpiry: (Runnable, Long) -> Unit = ::postSafetyClipboardExpiry,
) {
    val context = LocalContext.current
    var confirming by remember(number) { mutableStateOf(false) }
    var outcome by remember(number) { mutableStateOf<Int?>(null) }
    TextButton({ confirming = true }, Modifier.testTag(COPY_TAG)) {
        Text(stringResource(R.string.safety_copy))
    }
    outcome?.let { Text(stringResource(it), Modifier.testTag("safety-copy-result")) }
    if (confirming) {
        Confirm(COPY_TAG, R.string.safety_copy, listOf(R.string.safety_copy_warning), R.string.safety_copy, {
            confirming = false
        }) {
            confirming = false
            outcome = if (copySafetyNumber(context, number, scheduleExpiry)) {
                R.string.safety_copied
            } else {
                R.string.safety_copy_failed
            }
        }
    }
}

private fun postSafetyClipboardExpiry(expire: Runnable, delayMillis: Long) {
    Handler(Looper.getMainLooper()).postDelayed(expire, delayMillis)
}

private fun copySafetyNumber(context: Context, number: String, scheduleExpiry: (Runnable, Long) -> Unit): Boolean {
    val clipboard = context.applicationContext.getSystemService(ClipboardManager::class.java) ?: return false
    val token = UUID.randomUUID().toString()
    val clip = ClipData.newPlainText(context.getString(R.string.safety_title), number)
    clip.description.extras = PersistableBundle().apply {
        putBoolean(SENSITIVE_CLIP_KEY, true)
        putString(SAFETY_CLIP_KEY, token)
    }
    return runCatching {
        clipboard.setPrimaryClip(clip)
        scheduleExpiry({
            runCatching {
                if (clipboard.primaryClipDescription?.extras?.getString(SAFETY_CLIP_KEY) == token) {
                    val current = clipboard.primaryClip
                    val owned = current?.description?.extras?.getString(SAFETY_CLIP_KEY) == token
                    if (owned && current.getItemAt(0)?.text?.toString() == number) clipboard.clearPrimaryClip()
                }
            }.getOrDefault(Unit)
        }, SAFETY_CLIP_MS)
        true
    }.getOrDefault(false)
}
