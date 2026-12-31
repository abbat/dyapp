package com.dyapp

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.heightIn
import androidx.compose.material3.FilterChip
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.contentDescription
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

@Composable
internal fun ReactionPicker(
    current: List<ReactionView>,
    state: ReactionUiState,
    onSubmit: (String) -> Unit,
) {
    ModalBottomSheet(onDismissRequest = { state.picker = false }) {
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
    }
}
