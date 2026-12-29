package com.dyapp

import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.assertIsEnabled
import androidx.compose.ui.test.hasTestTag
import androidx.compose.ui.test.isEnabled
import androidx.compose.ui.test.isFocused
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performSemanticsAction
import org.junit.Rule
import org.junit.Test
import uniffi.dyapp.ChatState

class ChatMediaVisibilityTests {
    @get:Rule
    val compose = createComposeRule()

    @Test
    fun mediaControlsExistOnlyForOpenAtEveryLocaleAndScale() {
        val fixture = StickerPickerUiFixture(compose)
        for (language in listOf("en", "ru")) {
            val context = fixture.show(language)
            for (scale in listOf(1f, 2f)) {
                compose.runOnIdle {
                    fixture.scale.value = scale
                    fixture.state.value = ChatState.OPEN
                }
                compose.onNodeWithText(context.getString(R.string.chat_photo_attach)).assertIsEnabled()
                compose.awaitNode(hasTestTag("chat-stickers") and isEnabled())
                for (state in hiddenMediaStates()) {
                    compose.runOnIdle { fixture.state.value = state }
                    compose.onNodeWithText(context.getString(R.string.chat_photo_attach)).assertDoesNotExist()
                    compose.onNodeWithTag("chat-stickers").assertDoesNotExist()
                }
            }
        }
    }

    @Test
    fun hidingTheFocusedPickerClearsFocus() {
        val fixture = StickerPickerUiFixture(compose)
        fixture.show()
        compose.awaitNode(
            hasTestTag("chat-stickers") and isEnabled(),
        ).performSemanticsAction(SemanticsActions.RequestFocus)
        compose.runOnIdle { fixture.state.value = ChatState.CLOSED }
        compose.onAllNodes(isFocused()).assertCountEquals(0)
        compose.onNodeWithTag("chat-stickers").assertDoesNotExist()
    }

    private fun hiddenMediaStates() = listOf(
        null,
        ChatState.NONE,
        ChatState.REQUEST_RECEIVED,
        ChatState.REQUEST_SENT,
        ChatState.CLOSED,
    )
}
