package com.dyapp

import androidx.annotation.StringRes
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.ensureActive
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import uniffi.dyapp.ChatRevocation
import uniffi.dyapp.ChatSession
import uniffi.dyapp.LocalCollectionEntry

// What a people card shows: null peers while loading; [busy] while a change runs; [status] after a retry.
private class PeopleState {
    var peers by mutableStateOf<List<String>?>(null)
    var failed by mutableStateOf(false)
    var busy by mutableStateOf(false)
    var status by mutableStateOf<ChatStatus?>(null)
}

// Runs [change] when given, then reads the list with [list]; a failure keeps the last list.
private suspend fun PeopleState.refresh(
    active: Opened.Ready,
    list: (ChatSession) -> List<String>,
    change: ((ChatSession) -> Unit)? = null
) {
    if (busy) return
    busy = true
    val result = withContext(Dispatchers.IO) {
        runCatching {
            RustBridge.withChats(active) { chats ->
                change?.invoke(chats)
                list(chats)
            }
        }
    }
    currentCoroutineContext().ensureActive()
    busy = false
    failed = result.isFailure
    result.onSuccess { peers = it }
}

// Blocks [peer] again to repeat the token revocation and says what it came to, with the reason when it failed.
private suspend fun PeopleState.retry(active: Opened.Ready, peer: String) {
    if (busy) return
    busy = true
    status = null
    val result = withContext(Dispatchers.IO) { runCatching { RustBridge.withChats(active) { it.block(peer) } } }
    currentCoroutineContext().ensureActive()
    busy = false
    status = result.fold(
        { block ->
            val details = if (block.revocation == ChatRevocation.PENDING) block.detail else null
            ChatStatus(revocationText(block.revocation), details)
        },
        { ChatStatus(R.string.settings_blocked_retry_failed, it.toString()) }
    )
}

/** The Settings card listing the people the active identity blocked, each with Unblock and a revocation retry. */
@Composable
@PrototypeKey("settings-blocked")
internal fun BlockedCard(active: Opened.Ready) = key(active) {
    val scope = rememberCoroutineScope()
    val state = remember(active.slot.id) { PeopleState() }
    val list = { chats: ChatSession -> chats.blockedPeers() }
    val texts = PeopleTexts(
        R.string.settings_blocked,
        R.string.settings_blocked_none,
        R.string.settings_blocked_failed,
        R.string.settings_blocked_hint
    )
    LaunchedEffect(state) { state.refresh(active, list) }
    PeopleCard(state, texts, { scope.launch { state.refresh(active, list) } }) { peer, number ->
        BlockedActions(
            number,
            state.busy,
            { scope.launch { state.retry(active, peer) } },
            { scope.launch { state.refresh(active, list) { it.unblock(peer) } } }
        )
    }
}

@Composable
internal fun BlockedActions(number: Int, busy: Boolean, retry: () -> Unit, unblock: () -> Unit) {
    // Stacked: two long labels beside the Peer ID do not fit a 360 dp phone.
    Column(horizontalAlignment = Alignment.End) {
        TextButton(retry, Modifier.testTag("retry-revocation-$number"), enabled = !busy) {
            Text(stringResource(R.string.settings_blocked_retry))
        }
        TextButton(unblock, Modifier.testTag("unblock-$number"), enabled = !busy) {
            Text(stringResource(R.string.settings_unblock))
        }
    }
}

/** The Settings card listing the people the active identity passed on, each with Undo pass. */
@Composable
@PrototypeKey("settings-passed")
internal fun PassedCard(active: Opened.Ready) = key(active) {
    val scope = rememberCoroutineScope()
    val state = remember(active.slot.id) { PeopleState() }
    val list = { chats: ChatSession -> chats.passedPeers() }
    val texts = PeopleTexts(
        R.string.settings_passed,
        R.string.settings_passed_none,
        R.string.settings_passed_failed,
        R.string.settings_passed_hint
    )
    LaunchedEffect(state) { state.refresh(active, list) }
    PeopleCard(state, texts, { scope.launch { state.refresh(active, list) } }) { peer, number ->
        TextButton(
            { scope.launch { state.refresh(active, list) { it.setPassed(peer, false) } } },
            Modifier.testTag("unpass-$number"),
            enabled = !state.busy
        ) {
            Text(stringResource(R.string.settings_unpass))
        }
    }
}

// The title, empty, failure and hint texts of a people card.
private class PeopleTexts(
    @StringRes val title: Int,
    @StringRes val none: Int,
    @StringRes val failed: Int,
    @StringRes val hint: Int
)

// Retain collection-specific status and actions around the shared local pager.
@Composable
private fun PeopleCard(
    state: PeopleState,
    texts: PeopleTexts,
    refresh: () -> Unit,
    actions: @Composable (String, Int) -> Unit
) {
    val tag = if (texts.title == R.string.settings_blocked) "blocked" else "passed"
    FormCard(Modifier.testTag(tag)) {
        CardTitle(texts.title)
        PeopleRows(state, refresh, actions)
        PeopleStatus(tag, state, texts)
    }
}

@Composable
private fun PeopleRows(state: PeopleState, refresh: () -> Unit, actions: @Composable (String, Int) -> Unit) {
    val peers = state.peers
    val entries = remember(peers) { peers?.map { LocalCollectionEntry(it, "") } }
    if (peers == null && state.failed) {
        TextButton(refresh, Modifier.testTag("collection-refresh"), enabled = !state.busy) {
            Text(stringResource(R.string.collection_refresh))
        }
    } else {
        LocalCollectionView(state, entries, if (state.busy) null else refresh) { entry, number ->
            PeopleCollectionRow(entry.target, number, actions)
        }
    }
}

/** Full identifiers and action labels each retain the current row width at enlarged text. */
@Composable
internal fun PeopleCollectionRow(peer: String, number: Int, actions: @Composable (String, Int) -> Unit) {
    Column(Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(12.dp)) {
        Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(12.dp), Alignment.CenterVertically) {
            Avatar(peer)
            Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(12.dp)) {
                Caption(stringResource(R.string.collection_peer_id))
                IdentifierText(peer)
            }
        }
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.End) { actions(peer, number) }
    }
}

@Composable
private fun PeopleStatus(tag: String, state: PeopleState, texts: PeopleTexts) {
    if (state.peers?.isEmpty() == true) {
        Caption(stringResource(texts.none), Modifier.testTag("$tag-none"))
    }
    if (state.failed) {
        Caption(
            stringResource(texts.failed),
            Modifier.testTag("$tag-error").semantics { liveRegion = LiveRegionMode.Polite }
        )
    }
    state.status?.let { status ->
        val text = stringResource(status.text)
        val statusTag = "$tag-revoke-status"
        if (status.details == null) {
            Caption(text, Modifier.testTag(statusTag).semantics { liveRegion = LiveRegionMode.Polite })
        } else {
            ErrorNotice(text, statusTag, status.details, "$tag-revoke-details", "copy-$tag-revoke-details")
        }
    }
    Caption(stringResource(texts.hint))
}

/** What a block's token revocation came to, as Chats and the blocked people list say it. */
internal fun revocationText(revocation: ChatRevocation) = when (revocation) {
    ChatRevocation.PENDING -> R.string.chats_blocked_pending
    ChatRevocation.NOT_NEEDED -> R.string.chats_blocked_not_needed
    ChatRevocation.CONFIRMED -> R.string.chats_blocked_confirmed
}
