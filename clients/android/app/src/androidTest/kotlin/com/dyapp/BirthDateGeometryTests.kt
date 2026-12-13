package com.dyapp

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextFieldDefaults
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.assertTextEquals
import androidx.compose.ui.test.getUnclippedBoundsInRoot
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.width
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import uniffi.dyapp.ProfileScale
import uniffi.dyapp.profileScales

class BirthDateGeometryTests {
    @get:Rule
    val compose = createComposeRule()

    @Test
    fun savedBirthDateFitsAndMonthRemainsSelectableAtBothScales() {
        val scale = mutableFloatStateOf(1f)
        val birth = BirthInputs(mapOf(BIRTH_YEAR to 1988, BIRTH_MONTH to 12, BIRTH_DAY to 31), "", ProfileSeeking())
        val goal = profileScales().first { it.key == "relationship_goal" }
        val goalCode = goal.choices.first().code.toInt()
        var yearMinimum = 0.dp
        compose.setContent {
            Content(birth, goal, scale.floatValue) { yearMinimum = it }
        }
        for (fontScale in listOf(1f, 2f)) {
            compose.runOnIdle { scale.floatValue = fontScale }
            val year = compose.onNodeWithTag("birth-year")
            year.performScrollTo().assertIsDisplayed().assertTextEquals("1988")
            assertTrue(year.getUnclippedBoundsInRoot().width >= compose.runOnIdle { yearMinimum })
            for (value in listOf("12", "31")) {
                val text = compose.onNodeWithText(value, useUnmergedTree = true)
                text.performScrollTo().assertIsDisplayed()
                assertTrue(text.textLayout().textFitsLayout())
            }
            checkPickers(goalCode)
        }
    }

    @Composable
    private fun Content(birth: BirthInputs, goal: ProfileScale, scale: Float, measured: (Dp) -> Unit) {
        val density = LocalDensity.current
        CompositionLocalProvider(LocalDensity provides Density(density.density, scale)) {
            MaterialTheme {
                val padding = OutlinedTextFieldDefaults.contentPaddingWithoutLabel()
                val direction = LocalLayoutDirection.current
                val text = rememberTextMeasurer().measure(birth.year, MaterialTheme.typography.bodyLarge)
                val minimum = with(LocalDensity.current) { text.size.width.toDp() } +
                    padding.calculateLeftPadding(direction) + padding.calculateRightPadding(direction)
                SideEffect { measured(minimum) }
                Column(Modifier.width(328.dp).verticalScroll(rememberScrollState())) {
                    BirthDateFields(birth)
                    ScalePicker(goal, goal.choices.first().code.toInt(), R.string.profile_unset) {}
                }
            }
        }
    }

    private fun checkPickers(goalCode: Int) {
        val month = compose.onNodeWithTag("birth-month")
        month.performScrollTo().performClick()
        compose.onNodeWithTag("birth-month-none").performScrollTo().assertIsDisplayed().performClick()
        month.assertTextEquals("-").performClick()
        compose.onNodeWithTag("birth-month-12").performScrollTo().performClick()
        month.assertTextEquals("12")
        val goalPicker = compose.onNodeWithTag("profile-goal")
        goalPicker.performScrollTo().performClick()
        compose.onNodeWithTag("profile-goal-$goalCode").performScrollTo().assertIsDisplayed().performClick()
    }
}
