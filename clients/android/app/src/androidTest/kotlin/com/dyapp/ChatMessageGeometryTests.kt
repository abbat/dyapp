package com.dyapp

import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.MaterialTheme
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.test.assertTextEquals
import androidx.compose.ui.test.getUnclippedBoundsInRoot
import androidx.compose.ui.test.hasAnyAncestor
import androidx.compose.ui.test.hasTestTag
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onNodeWithTag
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test

class ChatMessageGeometryTests {
    @get:Rule
    val compose = createComposeRule()

    @Test
    fun cleanedUnicodeAndAProtocolSizedWordStayInsideTheirOwnBubbles() {
        val word = "x".repeat(WIRE_WORD_BYTES)
        compose.setContent {
            MaterialTheme {
                BoxWithConstraints(Modifier.fillMaxSize()) {
                    Column(Modifier.width(maxWidth * 0.75f).verticalScroll(rememberScrollState())) {
                        ChatBubble(message("peer", cleanWireUnicode), false, Modifier.testTag("unicode-bubble"))
                        ChatBubble(message("neighbor", "Next message"), false, Modifier.testTag("next-bubble"))
                        ChatBubble(message("peer", word), false, Modifier.testTag("word-bubble"))
                    }
                }
            }
        }
        checkBubble("unicode-bubble", cleanWireUnicode)
        val next = checkBubble("next-bubble", "Next message")
        val unicode = rowBounds("unicode-bubble")
        assertTrue("The neighbor must start after the previous row", next.top >= unicode.bottom)
        checkBubble("word-bubble", word)
        assertTrue("The long body must wrap", text("word-bubble").textLayout().lineCount > 1)
    }

    private fun text(tag: String) = compose.onNode(
        hasTestTag("chat-message-text") and hasAnyAncestor(hasTestTag(tag)),
        useUnmergedTree = true
    )

    private fun rowBounds(tag: String) = compose.onNodeWithTag(tag, useUnmergedTree = true)
        .getUnclippedBoundsInRoot()

    private fun checkBubble(tag: String, expected: String): androidx.compose.ui.unit.DpRect {
        val text = text(tag)
        text.assertTextEquals(expected)
        val bounds = text.getUnclippedBoundsInRoot()
        val row = rowBounds(tag)
        assertTrue("Text must fit its measured row", bounds.left >= row.left && bounds.right <= row.right)
        val layout = text.textLayout()
        assertTrue(
            "$tag must wrap inside its ${layout.size.width}px text box",
            (0 until layout.lineCount).all {
                layout.getLineLeft(it) >= -1f && layout.getLineRight(it) <= layout.size.width + 1f
            }
        )
        return row
    }
}
