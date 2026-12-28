package com.dyapp

import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.ui.platform.LocalFocusManager
import uniffi.dyapp.ChatState

@Composable
internal fun ChatMediaControls(state: ChatState?, form: ChatForm) {
    val focusManager = LocalFocusManager.current
    LaunchedEffect(state) { if (state != ChatState.OPEN) focusManager.clearFocus() }
    if (state == ChatState.OPEN) {
        ChatPhotoPicker(!form.busy)
        ChatStickerPicker(!form.busy && !form.sending)
    }
}
