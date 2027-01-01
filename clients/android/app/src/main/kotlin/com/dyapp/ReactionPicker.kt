package com.dyapp

import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.heightIn
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.FilterChip
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.Modifier
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.onLongClick
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import uniffi.dyapp.ReactionView

@Composable
private fun ReactionChoice(
    definition: ReactionDefinition,
    current: List<ReactionView>,
    busy: Boolean,
    onSubmit: (String) -> Unit,
) {
    val mine = current.any { it.emoji == definition.emoji && it.mine }
    val action = reactionAction(definition.name, mine)
    FilterChip(
        selected = mine,
        onClick = { onSubmit(definition.emoji) },
        label = { Text(definition.emoji) },
        enabled = !busy,
        modifier = Modifier.heightIn(min = 48.dp).semantics {
            contentDescription = action
        },
    )
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
internal fun ReactionPicker(
    current: List<ReactionView>,
    state: ReactionUiState,
    onSubmit: (String) -> Unit,
    additionalContent: @Composable () -> Unit = {},
) {
    ModalBottomSheet(onDismissRequest = { state.picker = false }) {
        Column(Modifier.testTag("reaction-picker")) {
            FlowRow(
                horizontalArrangement = Arrangement.spacedBy(Spacing.compact),
                verticalArrangement = Arrangement.spacedBy(Spacing.compact),
            ) {
                reactionDefinitions.forEach { ReactionChoice(it, current, state.busy, onSubmit) }
            }
            if (state.busy) {
                Text(stringResource(R.string.reaction_pending))
            }
            if (state.failed) {
                Text(stringResource(R.string.reaction_failed))
            }
            additionalContent()
        }
    }
}

@Composable
internal fun ReactionLongPress(
    menu: ReactionMenu,
    bubble: @Composable (Modifier) -> Unit,
    sheetContent: @Composable (dismiss: () -> Unit) -> Unit = {},
) {
    val target = menu.target
    val state = rememberReactionUiState(target)
    val scope = rememberCoroutineScope()
    val label = stringResource(R.string.reaction_picker)
    bubble(
        Modifier.pointerInput(target.groupId.toList(), target.author, target.id.toList()) {
            detectTapGestures(onLongPress = { state.picker = true })
        }.semantics {
            onLongClick(label) {
                state.picker = true
                true
            }
        }
    )
    if (state.picker) {
        ReactionPicker(menu.current, state, { emoji ->
            state.submit(scope, ReactionRequest(target, menu.current, menu.onReact, emoji))
        }) {
            sheetContent { state.picker = false }
        }
    }
}
