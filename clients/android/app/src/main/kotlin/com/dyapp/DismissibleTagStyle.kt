package com.dyapp

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp

internal data class DismissibleTagStyle(
    val itemTag: (Int) -> String,
    val removeTag: (Int) -> String,
    val label: @Composable (String) -> String,
)

private data class DismissibleTagContent(
    val value: String,
    val itemTag: String,
    val removeTag: String,
    val label: String,
)

@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun DismissibleTags(values: List<String>, style: DismissibleTagStyle, onRemove: (Int) -> Unit) {
    FlowRow(
        Modifier.fillMaxWidth(),
        horizontalArrangement = Arrangement.spacedBy(Spacing.compact),
        verticalArrangement = Arrangement.spacedBy(Spacing.compact),
    ) {
        values.forEachIndexed { index, value ->
            val content = DismissibleTagContent(
                value,
                style.itemTag(index),
                style.removeTag(index),
                style.label(value),
            )
            DismissibleTag(content) { onRemove(index) }
        }
    }
}

@Composable
private fun DismissibleTag(content: DismissibleTagContent, remove: () -> Unit) {
    Surface(
        shape = RoundedCornerShape(Spacing.regular),
        color = MaterialTheme.colorScheme.surface,
        border = BorderStroke(1.dp, MaterialTheme.colorScheme.outlineVariant),
    ) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text(
                content.value,
                Modifier.weight(1f, fill = false)
                    .padding(start = Spacing.compact, top = Spacing.tight, bottom = Spacing.tight)
                    .testTag(content.itemTag),
            )
            IconButton(
                remove,
                Modifier.size(48.dp).testTag(content.removeTag)
                    .semantics { contentDescription = content.label },
            ) {
                Icon(painterResource(R.drawable.ic_close), contentDescription = null)
            }
        }
    }
}
