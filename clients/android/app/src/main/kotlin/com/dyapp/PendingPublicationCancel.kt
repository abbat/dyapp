package com.dyapp

import androidx.compose.material3.Button
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.res.stringResource
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

@Composable
internal fun PendingPublicationCancel(opened: Opened.Ready, publishing: Boolean, resumedVersion: ULong?) {
    var pending by remember(opened) { mutableStateOf<ByteArray?>(null) }
    var cancelling by remember(opened) { mutableStateOf(false) }
    var failed by remember(opened) { mutableStateOf(false) }
    val scope = rememberCoroutineScope()
    LaunchedEffect(opened, publishing, cancelling, resumedVersion) {
        if (!publishing && !cancelling) pending = readPendingPublication(opened)
    }
    pending?.let { id ->
        Button(
            onClick = {
                cancelling = true
                scope.launch {
                    try {
                        failed = !cancelPendingPublication(opened, id)
                    } finally {
                        cancelling = false
                    }
                }
            },
            modifier = Modifier.testTag("profile-cancel-pending-publication"),
            enabled = !publishing && !cancelling,
        ) { Text(stringResource(R.string.profile_cancel_pending_publication)) }
    }
    if (failed) Text(stringResource(R.string.profile_cancel_pending_publication_failed))
}

private suspend fun readPendingPublication(opened: Opened.Ready): ByteArray? =
    withContext(Dispatchers.IO) {
        runCatching { RustBridge.withChats(opened) { it.pendingPublicationId() } }.getOrNull()
    }

internal suspend fun cancelPendingPublication(opened: Opened.Ready, id: ByteArray): Boolean =
    withContext(Dispatchers.IO) {
        runCatching { RustBridge.withChats(opened) { it.cancelPendingPublication(id) } }.getOrDefault(false)
    }
