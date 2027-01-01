package com.dyapp

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.material3.AssistChip
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import uniffi.dyapp.ChatMessage
import uniffi.dyapp.ChatPhoto
import uniffi.dyapp.ChatSticker
import uniffi.dyapp.ReactionView

internal const val THUMBS_UP = "\uD83D\uDC4D"
private const val HEART = "\u2764\uFE0F"
private const val JOY = "\uD83D\uDE02"
private const val OPEN_MOUTH = "\uD83D\uDE2E"
private const val CRYING = "\uD83D\uDE22"
private const val FOLDED_HANDS = "\uD83D\uDE4F"

internal data class ReactionDefinition(
    val name: String,
    val emoji: String,
    val label: Int,
    val add: Int,
    val remove: Int,
)

internal val reactionDefinitions = listOf(
    ReactionDefinition(
        "thumbsUp",
        THUMBS_UP,
        R.string.reaction_name_thumbs_up,
        R.string.reaction_add_thumbs_up,
        R.string.reaction_remove_thumbs_up,
    ),
    ReactionDefinition(
        "heart",
        HEART,
        R.string.reaction_name_heart,
        R.string.reaction_add_heart,
        R.string.reaction_remove_heart,
    ),
    ReactionDefinition(
        "joy",
        JOY,
        R.string.reaction_name_joy,
        R.string.reaction_add_joy,
        R.string.reaction_remove_joy,
    ),
    ReactionDefinition(
        "openMouth",
        OPEN_MOUTH,
        R.string.reaction_name_open_mouth,
        R.string.reaction_add_open_mouth,
        R.string.reaction_remove_open_mouth,
    ),
    ReactionDefinition(
        "crying",
        CRYING,
        R.string.reaction_name_crying,
        R.string.reaction_add_crying,
        R.string.reaction_remove_crying,
    ),
    ReactionDefinition(
        "foldedHands",
        FOLDED_HANDS,
        R.string.reaction_name_folded_hands,
        R.string.reaction_add_folded_hands,
        R.string.reaction_remove_folded_hands,
    ),
)

internal class ReactionTarget(
    val groupId: ByteArray,
    val author: String,
    val id: ByteArray,
)

internal class ReactionMenu(
    val target: ReactionTarget,
    val current: List<ReactionView>,
    val onReact: ReactionAction,
)

internal data class ReactionRequest(
    val target: ReactionTarget,
    val current: List<ReactionView>,
    val onReact: ReactionAction,
    val emoji: String,
)

internal class ReactionUiState {
    var picker by mutableStateOf(false)
    var busy by mutableStateOf(false)
    var failed by mutableStateOf(false)
    var disclosure by mutableStateOf<String?>(null)

    fun submit(scope: CoroutineScope, request: ReactionRequest) {
        if (busy) return
        busy = true
        failed = false
        scope.launch {
            val current = request.current.firstOrNull { it.emoji == request.emoji }
            val result = withContext(Dispatchers.IO) {
                request.onReact(request.target, request.emoji, current?.mine == true)
            }
            busy = false
            failed = result.isFailure
            picker = !result.isSuccess
        }
    }
}

@Composable
private fun reactionName(name: String) = stringResource(
    reactionDefinitions.first { it.name == name }.label
)

@Composable
internal fun reactionAction(name: String, remove: Boolean): String {
    val definition = reactionDefinitions.first { it.name == name }
    return stringResource(if (remove) definition.remove else definition.add)
}

@Composable
internal fun rememberReactionUiState(target: ReactionTarget) = remember(
    target.groupId.toList(),
    target.author,
    target.id.toList(),
) { ReactionUiState() }

@Composable
private fun ReactionAggregate(reaction: ReactionView, onDisclosure: (String) -> Unit) {
    val name = reactionDefinitions.firstOrNull { it.emoji == reaction.emoji }?.name ?: return
    val reactorNames = mutableListOf<String>()
    for (peer in reaction.reactors) reactorNames += contactLabel(peer, null)
    val reactors = reactorNames.joinToString()
    val nameLabel = reactionName(name)
    val pending = if (reaction.pending) "\u2026" else ""
    val aggregate = "${reaction.emoji} ${reaction.count}$pending"
    AssistChip(
        onClick = { onDisclosure(reaction.emoji) },
        label = { Text(aggregate) },
        modifier = Modifier.heightIn(min = 48.dp).semantics {
            contentDescription = "$nameLabel: ${reaction.count} \u2014 $reactors"
        },
        border = if (reaction.mine || reaction.unread) {
            BorderStroke(2.dp, MaterialTheme.colorScheme.primary)
        } else {
            BorderStroke(1.dp, MaterialTheme.colorScheme.outlineVariant)
        },
    )
}

@Composable
private fun ReactionAggregates(
    current: List<ReactionView>,
    onDisclosure: (String) -> Unit,
    onPicker: () -> Unit,
) {
    val pickerLabel = stringResource(R.string.reaction_picker)
    val add = "+"
    FlowRow(
        horizontalArrangement = Arrangement.spacedBy(Spacing.compact),
        verticalArrangement = Arrangement.spacedBy(Spacing.compact),
    ) {
        current.forEach { ReactionAggregate(it, onDisclosure) }
        AssistChip(
            onClick = onPicker,
            label = { Text(add) },
            modifier = Modifier.heightIn(min = 48.dp).semantics {
                contentDescription = pickerLabel
            },
        )
    }
}

@Composable
private fun ReactionDisclosure(emoji: String?, current: List<ReactionView>) {
    val reaction = current.firstOrNull { it.emoji == emoji } ?: return
    val reactorsLabel = stringResource(R.string.reaction_reactors)
    val reactorNames = mutableListOf<String>()
    for (peer in reaction.reactors) reactorNames += contactLabel(peer, null)
    Text(
        reactorNames.joinToString(),
        style = MaterialTheme.typography.bodySmall,
        modifier = Modifier.testTag("reaction-reactor-list").semantics {
            contentDescription = reactorsLabel
        },
    )
}

@Composable
private fun ReactionContent(
    target: ReactionTarget,
    current: List<ReactionView>,
    onReact: ReactionAction,
) {
    val state = rememberReactionUiState(target)
    val scope = rememberCoroutineScope()
    val submit = { emoji: String ->
        state.submit(scope, ReactionRequest(target, current, onReact, emoji))
    }
    Column(Modifier.fillMaxWidth()) {
        ReactionAggregates(current, { state.disclosure = it }, { state.picker = true })
        ReactionDisclosure(state.disclosure, current)
    }
    if (state.picker) {
        ReactionPicker(current, state, submit)
    }
}

@Composable
internal fun MessageReactions(message: ChatMessage, onReact: ReactionAction) =
    ReactionContent(ReactionTarget(message.groupId, message.author, message.id), message.reactions, onReact)

@Composable
internal fun MessageReactions(photo: ChatPhoto, onReact: ReactionAction) =
    ReactionContent(ReactionTarget(photo.groupId, photo.author, photo.id), photo.reactions, onReact)

@Composable
internal fun MessageReactions(sticker: ChatSticker, onReact: ReactionAction) =
    ReactionContent(ReactionTarget(sticker.groupId, sticker.author, sticker.id), sticker.reactions, onReact)
