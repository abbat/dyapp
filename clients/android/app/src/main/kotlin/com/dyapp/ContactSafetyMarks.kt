package com.dyapp

import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.res.stringResource
import kotlinx.coroutines.Dispatchers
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
