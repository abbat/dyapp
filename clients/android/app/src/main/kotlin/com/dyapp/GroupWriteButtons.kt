package com.dyapp

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.res.stringResource

@Composable
internal fun GroupWriteButtons(state: GroupWriteState) {
    Row(horizontalArrangement = Arrangement.spacedBy(Spacing.regular)) {
        TextButton(
            { state.show(GroupWriteKind.CREATE) },
            Modifier.testTag("group-create"),
            enabled = !state.busy,
        ) { Text(stringResource(R.string.groups_create)) }
        TextButton(
            { state.show(GroupWriteKind.JOIN) },
            Modifier.testTag("group-join"),
            enabled = !state.busy,
        ) { Text(stringResource(R.string.groups_join)) }
    }
}
