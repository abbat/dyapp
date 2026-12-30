package com.dyapp

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.mutableStateOf
import androidx.compose.ui.Modifier
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.test.assertContentDescriptionEquals
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.assertIsFocused
import androidx.compose.ui.test.getUnclippedBoundsInRoot
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.performKeyInput
import androidx.compose.ui.test.performScrollTo
import androidx.compose.ui.test.performSemanticsAction
import androidx.compose.ui.unit.dp
import androidx.test.platform.app.InstrumentationRegistry
import com.dyapp.ui.theme.DYAppTheme
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test

class DismissibleTagsTests {
    @get:Rule
    val compose = createComposeRule()

    private fun show(values: List<String>) {
        val interests = mutableStateOf(values)
        compose.setContent {
            DYAppTheme {
                Column(Modifier.verticalScroll(rememberScrollState())) {
                    ProfileInterestField(interests)
                }
            }
        }
    }

    @Test
    fun emptyInterestsHaveNoPhantomRemoveAction() {
        show(emptyList())
        compose.onNodeWithTag("profile-interest-remove-0").assertDoesNotExist()
    }

    @Test
    fun maximumLongTagsKeepCloseTargetsAndKeyboardFocus() {
        val values = (1..32).map { it.toString().padStart(60, '0') + "xxxx" }
        show(values)
        val context = InstrumentationRegistry.getInstrumentation().targetContext
        for (index in listOf(0, 31)) {
            val value = values[index]
            assertEquals(64, value.length)
            val close = compose.onNodeWithTag("profile-interest-remove-$index").performScrollTo()
                .assertIsDisplayed()
                .assertContentDescriptionEquals(
                    context.getString(R.string.profile_interest_remove, value)
                )
            val bounds = close.getUnclippedBoundsInRoot()
            assertTrue("Close targets stay at least 48dp wide", bounds.right - bounds.left >= 48.dp)
            assertTrue("Close targets stay at least 48dp high", bounds.bottom - bounds.top >= 48.dp)
        }
        compose.onNodeWithTag("profile-interest-remove-31")
            .performSemanticsAction(SemanticsActions.RequestFocus)
        compose.onNodeWithTag("profile-interest-remove-31").performKeyInput {
            keyDown(Key.Enter)
            keyUp(Key.Enter)
        }
        compose.onNodeWithTag("profile-interest-remove-31").assertDoesNotExist()
        compose.onNodeWithTag("profile-interests").assertIsFocused()
        compose.onNodeWithTag("profile-interest-remove-30").performScrollTo().assertIsDisplayed()
    }
}
