package com.dyapp

import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.MutableState
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.input.key.KeyEventType
import androidx.compose.ui.input.key.key
import androidx.compose.ui.input.key.onPreviewKeyEvent
import androidx.compose.ui.input.key.type
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.input.ImeAction
import uniffi.dyapp.appendProfileInterests
import uniffi.dyapp.profileInterestLimits

/** Kotlin retains typed input; canonicalization and admission belong to the common core. */
@Composable
internal fun ProfileInterestField(interests: MutableState<List<String>>) {
    val limits = remember { profileInterestLimits() }
    val focus = remember { FocusRequester() }
    val entry = remember(interests) { InterestEntry(interests) }
    FormCard {
        CardTitle(R.string.profile_interests)
        InterestTags(interests, entry, focus)
        InterestInput(entry, focus, limits.maxTags.toString(), limits.maxTagChars.toString())
        TextButton(
            onClick = {
                entry.submit()
                focus.requestFocus()
            },
            modifier = Modifier.testTag("profile-interest-add"),
            enabled = entry.typed.value.isNotBlank()
        ) { Text(stringResource(R.string.profile_interest_add)) }
    }
}

@Composable
private fun InterestTags(interests: MutableState<List<String>>, entry: InterestEntry, focus: FocusRequester) {
    DismissibleTags(
        interests.value,
        DismissibleTagStyle(
            itemTag = { "profile-interest-item-$it" },
            removeTag = { "profile-interest-remove-$it" },
            label = { stringResource(R.string.profile_interest_remove, it) },
        ),
        onRemove = { index ->
            interests.value = interests.value.filterIndexed { position, _ -> position != index }
            entry.invalid.value = false
            focus.requestFocus()
        },
    )
}

private class InterestEntry(private val interests: MutableState<List<String>>) {
    val typed = mutableStateOf("")
    val invalid = mutableStateOf(false)

    fun edit(input: String) {
        if ('\n' in input || '\r' in input) {
            append(input, pasted = true)
        } else {
            typed.value = input
            invalid.value = false
        }
    }

    fun submit() {
        if (typed.value.isNotBlank()) append(typed.value, pasted = false)
    }

    private fun append(input: String, pasted: Boolean) {
        val updated = appendProfileInterests(interests.value, input, pasted)
        invalid.value = updated == null
        if (updated != null) {
            interests.value = updated
            typed.value = ""
        }
    }
}

@Composable
private fun InterestInput(entry: InterestEntry, focus: FocusRequester, count: String, length: String) {
    OutlinedTextField(
        entry.typed.value,
        entry::edit,
        Modifier.fillMaxWidth().focusRequester(focus).testTag("profile-interests")
            .onPreviewKeyEvent { event ->
                if (event.key != Key.Enter) return@onPreviewKeyEvent false
                if (event.type == KeyEventType.KeyUp) entry.submit()
                true
            },
        label = { Text(stringResource(R.string.profile_interest_add)) },
        maxLines = 1,
        keyboardOptions = KeyboardOptions(imeAction = ImeAction.Done),
        keyboardActions = KeyboardActions(onDone = { entry.submit() }),
        isError = entry.invalid.value,
        supportingText = { InterestHint(entry.invalid.value, count, length) }
    )
}

@Composable
private fun InterestHint(invalid: Boolean, count: String, length: String) {
    Text(
        if (invalid) {
            stringResource(R.string.profile_interests_invalid)
        } else {
            stringResource(R.string.profile_interests_hint, count, length)
        }
    )
}
