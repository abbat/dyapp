package com.dyapp

import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.res.stringResource
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import uniffi.dyapp.ChatHistory
import uniffi.dyapp.ChatState

@Composable
internal fun ForgetPacksMenuItem(history: ChatHistory?, onClick: () -> Unit) {
    if (history != null && history.state != ChatState.NONE) {
        DropdownMenuItem(
            text = { Text(stringResource(R.string.chat_forget_packs)) },
            onClick = onClick,
            Modifier.testTag("chat-forget-packs")
        )
    }
}

/** Revoke this chat peer's historical sticker sharing permission. */
internal fun CoroutineScope.forgetSharedPacks(form: ChatForm, feed: ChatFeed, peer: String) {
    form.busy = true
    launch {
        withContext(Dispatchers.IO) { feed.forgetSharedPacks(peer) }
            .onSuccess { form.status = null }
            .onFailure { form.status = ChatStatus(R.string.chat_forget_packs_failed, it.toString()) }
        form.busy = false
    }
}
