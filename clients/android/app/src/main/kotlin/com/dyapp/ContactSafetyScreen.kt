package com.dyapp

import androidx.activity.compose.BackHandler
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontFamily
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import uniffi.dyapp.ContactVerificationState

@Composable
internal fun ContactSafetyEntry(feed: ChatFeed, peer: String, onOpen: () -> Unit) {
    ContactSafetyMarks(feed, listOf(peer)) { ContactSafetyMark(peer) }
    TextButton(onOpen, Modifier.testTag("view-safety")) { Text(stringResource(R.string.safety_title)) }
}

private val LocalSafetyMarks = staticCompositionLocalOf<Map<String, ContactVerificationState>> { emptyMap() }

@Composable
internal fun ContactSafetyMarks(feed: ChatFeed, peers: List<String>, content: @Composable () -> Unit) {
    val version = feed.version to LocalPeerPhotos.current?.fetched
    var marks by remember(feed, peers, version) { mutableStateOf(emptyMap<String, ContactVerificationState>()) }
    LaunchedEffect(feed, peers, version) {
        if (peers.isEmpty()) return@LaunchedEffect
        marks = withContext(Dispatchers.IO) { feed.contactSafetyMarks(peers) }
    }
    CompositionLocalProvider(LocalSafetyMarks provides marks, content = content)
}

@Composable
internal fun ContactSafetyMark(peer: String) {
    val status = LocalSafetyMarks.current[peer] ?: return
    val label = when {
        status.newDevice -> R.string.safety_new_device
        status.verified -> R.string.safety_verified
        else -> return
    }
    Caption(stringResource(label), Modifier.testTag("contact-safety-mark"))
}

@Composable
@PrototypeKey("profile-safety")
internal fun ContactSafetyScreen(feed: ChatFeed, peer: String, onBack: () -> Unit) {
    val state = remember(feed, peer) { ContactSafetyState(contactSafetyCalls(feed, peer)) }
    val scope = rememberCoroutineScope()
    var confirming by remember(state) { mutableStateOf(false) }
    val apply: (ContactSafetyAction) -> Unit = { scope.launch { state.perform(it) } }
    LaunchedEffect(state, feed.version, LocalPeerPhotos.current?.fetched) { state.refresh() }
    BackHandler(onBack = onBack)

    Page(
        actions = {
            ContactSafetyFooter(state, onBack, { confirming = true }, apply)
        },
    ) {
        PageTitle(R.string.safety_title, Modifier.testTag("contact-safety"))
        ContactSafetyContent(state, { scope.launch { state.refresh() } }) { code ->
            key(state) { ContactSafetyTools(feed.opened.peerId, peer, code) }
        }
    }
    if (confirming) {
        SafetyConfirm(state, { confirming = false }) {
            confirming = false
            apply(ContactSafetyAction.CONFIRM)
        }
    }
}

@Composable
private fun SafetyConfirm(state: ContactSafetyState, onDismiss: () -> Unit, onConfirm: () -> Unit) = Confirm(
    "safety-confirm",
    R.string.safety_confirm,
    listOf(R.string.safety_compare),
    R.string.safety_confirm,
    onCancel = onDismiss,
    admitted = { state.canPerform(ContactSafetyAction.CONFIRM) },
    onConfirm = onConfirm,
)

@Composable
private fun ContactSafetyContent(
    state: ContactSafetyState,
    retry: () -> Unit,
    tools: @Composable (ContactSafetyCode) -> Unit,
) {
    val verification = state.verification
    when {
        state.loading && state.code == null || state.action != null -> {
            SafetyProgress()
        }
        state.failed -> {
            Text(stringResource(R.string.safety_failed), Modifier.testTag("safety-failed"))
            TextButton(retry) { Text(stringResource(R.string.search_retry)) }
        }
        verification?.newDevice == true -> {
            Text(stringResource(R.string.safety_new_device), Modifier.testTag("safety-new-device"))
        }
        verification != null -> {
            SafetyComparison(state, verification, tools)
        }
    }
}

@Composable
private fun SafetyProgress() = CircularProgressIndicator(Modifier.testTag("safety-working"))

@Composable
private fun SafetyComparison(
    state: ContactSafetyState,
    verification: ContactVerificationState,
    tools: @Composable (ContactSafetyCode) -> Unit,
) {
    if (state.loading) {
        SafetyProgress()
    } else {
        val label = if (verification.verified) R.string.safety_verified else R.string.safety_unverified
        Text(stringResource(label), Modifier.testTag("safety-status"))
    }
    state.code?.let { code ->
        Text(code.number, Modifier.testTag("safety-number"), fontFamily = FontFamily.Monospace)
        CoreQr(code.matrix, stringResource(R.string.safety_qr), "safety-qr")
        Caption(stringResource(R.string.safety_compare))
        tools(code)
    }
}

@Composable
private fun ContactSafetyFooter(
    state: ContactSafetyState,
    onBack: () -> Unit,
    onConfirm: () -> Unit,
    apply: (ContactSafetyAction) -> Unit,
) {
    ContactSafetyActions(state) { request ->
        if (request == ContactSafetyAction.CONFIRM) onConfirm() else apply(request)
    }
    TextButton(onBack, Modifier.testTag("safety-back")) { Text(stringResource(R.string.lock_back)) }
}

@Composable
private fun ContactSafetyActions(state: ContactSafetyState, apply: (ContactSafetyAction) -> Unit) {
    val verification = state.verification ?: return
    val (action, label) = when {
        verification.newDevice -> ContactSafetyAction.ACKNOWLEDGE to R.string.safety_acknowledge
        verification.verified -> ContactSafetyAction.REMOVE_MARK to R.string.safety_remove
        state.code != null -> ContactSafetyAction.CONFIRM to R.string.safety_confirm
        else -> return
    }
    TextButton(
        onClick = { apply(action) },
        modifier = Modifier.testTag("safety-apply"),
        enabled = state.action == null && !state.loading,
    ) { Text(stringResource(label)) }
}
