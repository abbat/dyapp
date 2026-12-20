package com.dyapp

import androidx.compose.runtime.Composable
import uniffi.dyapp.ContactNameView

/** The clear and block confirmations with their distinct effects. */
@Composable
@PrototypeKey("chat-block-dialog")
internal fun ClearOrBlockConfirm(form: ChatForm, actions: ChatActions, name: ContactNameView?) {
    val cancel = { form.dialog.value = null }
    when (form.dialog.value) {
        ChatDialog.CLEAR -> ChatClearDialog(form, name, actions.onClear)
        ChatDialog.BLOCK -> Confirm(
            "block",
            R.string.block_title,
            listOf(R.string.block_text),
            R.string.chat_block,
            cancel,
            admitted = { !form.busy && form.dialog.value == ChatDialog.BLOCK }
        ) {
            cancel()
            actions.onBlock()
        }
        ChatDialog.FORGET_PACKS -> Confirm(
            "chat-forget-packs",
            R.string.chat_forget_packs,
            listOf(R.string.chat_forget_packs_message),
            R.string.chat_forget_packs,
            cancel,
            admitted = { !form.busy && form.dialog.value == ChatDialog.FORGET_PACKS }
        ) {
            cancel()
            actions.onForgetPacks()
        }
        null -> Unit
    }
}
