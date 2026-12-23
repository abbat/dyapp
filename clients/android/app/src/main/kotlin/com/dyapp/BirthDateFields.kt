package com.dyapp

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.OutlinedTextFieldDefaults
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp

private const val NO_PART = "-"
private const val LAST_MONTH = 12
private const val LAST_DAY = 31
private const val BIRTH_PART_COUNT = 3

private val DateGap = Spacing.compact
private val DatePickerPadding = PaddingValues(horizontal = Spacing.compact)

// The typed fields of the basics card: the birth date parts, the height and about.
internal class BirthInputs(saved: Map<String, Int>, about: String, seeking: ProfileSeeking) {
    var year by mutableStateOf(saved[BIRTH_YEAR]?.toString().orEmpty())
    var month by mutableStateOf(saved[BIRTH_MONTH]?.toString().orEmpty())
    var day by mutableStateOf(saved[BIRTH_DAY]?.toString().orEmpty())
    var height by mutableStateOf(saved[HEIGHT]?.toString().orEmpty())
    var about by mutableStateOf(about)
    val seeking = SeekingInputs(seeking)
}

@Composable
internal fun BirthDateFields(birth: BirthInputs) {
    BoxWithConstraints(Modifier.fillMaxWidth()) {
        val widths = birthRowMinimumWidth(birth)
        if (widths + DateGap * 2 <= maxWidth) {
            Row(horizontalArrangement = Arrangement.spacedBy(DateGap)) {
                BirthDateControls(birth, Modifier.weight(1f))
            }
        } else {
            Column(verticalArrangement = Arrangement.spacedBy(DateGap)) {
                BirthDateControls(birth, Modifier.fillMaxWidth())
            }
        }
    }
    parseBirthParts(birth.year, birth.month, birth.day)?.let(::possibleAgeOnUtcToday)?.let {
        Caption(stringResource(R.string.profile_age_search, it), Modifier.testTag("profile-age"))
    }
}

@Composable
private fun birthRowMinimumWidth(birth: BirthInputs): Dp {
    val measurer = rememberTextMeasurer()
    val density = LocalDensity.current
    val direction = LocalLayoutDirection.current
    val yearStyle = MaterialTheme.typography.bodyLarge
    val partStyle = MaterialTheme.typography.labelLarge
    val yearPadding = OutlinedTextFieldDefaults.contentPaddingWithoutLabel()
    val yearSample = birth.year.ifEmpty { "0000" }
    val widestYear = maxOf(
        measurer.measure(yearSample, yearStyle).size.width,
        measurer.measure("0000", yearStyle).size.width
    )
    val widestPart = listOf("12", "31", birth.month, birth.day).maxOf {
        measurer.measure(it, partStyle).size.width
    }
    val yearWidth = with(density) { widestYear.toDp() } +
        yearPadding.calculateLeftPadding(direction) + yearPadding.calculateRightPadding(direction)
    val partWidth = with(density) { widestPart.toDp() } +
        DatePickerPadding.calculateLeftPadding(direction) + DatePickerPadding.calculateRightPadding(direction)
    return maxOf(yearWidth, partWidth) * BIRTH_PART_COUNT
}

@Composable
private fun BirthDateControls(birth: BirthInputs, modifier: Modifier) {
    val year = stringResource(R.string.profile_birth_part_year)
    Column(modifier, Arrangement.spacedBy(Spacing.tight)) {
        Caption(year)
        OutlinedTextField(
            birth.year,
            { birth.year = it },
            singleLine = true,
            keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number),
            modifier = Modifier.fillMaxWidth().testTag("birth-year").semantics { contentDescription = year }
        )
    }
    BirthSelect(modifier, R.string.profile_birth_part_month, "birth-month", birth.month, LAST_MONTH) {
        birth.month = it
    }
    BirthSelect(modifier, R.string.profile_birth_part_day, "birth-day", birth.day, LAST_DAY) { birth.day = it }
}

@Composable
private fun BirthChoices(tag: String, last: Int, onPick: (String) -> Unit) {
    DropdownMenuItem(
        text = { Text(NO_PART) },
        onClick = { onPick("") },
        modifier = Modifier.testTag("$tag-none")
    )
    for (part in 1..last) {
        DropdownMenuItem(
            text = { Text(part.toString()) },
            onClick = { onPick("$part") },
            modifier = Modifier.testTag("$tag-$part")
        )
    }
}

@Composable
@Suppress("LongParameterList") // Month and day differ in each of these.
private fun BirthSelect(
    modifier: Modifier,
    name: Int,
    tag: String,
    value: String,
    last: Int,
    onPick: (String) -> Unit
) {
    var expanded by remember { mutableStateOf(false) }
    Column(modifier, Arrangement.spacedBy(Spacing.tight)) {
        Caption(stringResource(name))
        Box {
            // As tall as the year field beside it.
            OutlinedButton(
                { expanded = true },
                Modifier.fillMaxWidth().heightIn(min = 56.dp).testTag(tag),
                shape = MaterialTheme.shapes.extraSmall,
                contentPadding = DatePickerPadding
            ) {
                Text(value.ifEmpty { NO_PART })
            }
            DropdownMenu(expanded, { expanded = false }) {
                BirthChoices(tag, last) { part ->
                    onPick(part)
                    expanded = false
                }
            }
        }
    }
}
