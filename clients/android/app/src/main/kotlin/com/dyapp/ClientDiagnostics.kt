package com.dyapp

import androidx.compose.material3.Button
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.res.stringResource
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

private data class Diagnostics(val received: ULong?, val sent: ULong?, val storage: ULong?)

@Composable
internal fun ClientDiagnostics(active: Opened.Ready) {
    var revision by remember(active.slot.id) { mutableIntStateOf(0) }
    var snapshot by remember(active.slot.id) { mutableStateOf<Diagnostics?>(null) }
    var loading by remember(active.slot.id) { mutableStateOf(true) }
    LaunchedEffect(active.slot.id, revision) {
        loading = true
        snapshot = withContext(Dispatchers.IO) {
            runCatching {
                RustBridge.withChats(active) { session ->
                    val traffic = session.clientTraffic()
                    Diagnostics(traffic?.received, traffic?.sent, session.messageStoreBytes())
                }
            }.getOrNull()
        }
        loading = false
    }
    Text(stringResource(R.string.diagnostics_title))
    DiagnosticMetrics(snapshot)
    DiagnosticRefresh(loading) {
        loading = true
        revision++
    }
}

@Composable
private fun DiagnosticRefresh(loading: Boolean, refresh: () -> Unit) {
    if (loading) LinearProgressIndicator()
    Button(
        onClick = refresh,
        modifier = Modifier.testTag("diagnostics-refresh"),
        enabled = !loading,
    ) {
        Text(stringResource(R.string.diagnostics_refresh))
    }
}

@Composable
private fun DiagnosticMetrics(snapshot: Diagnostics?) {
    DiagnosticMetric(R.string.diagnostics_received, snapshot?.received, "diagnostics-received")
    DiagnosticMetric(R.string.diagnostics_sent, snapshot?.sent, "diagnostics-sent")
    DiagnosticMetric(R.string.diagnostics_storage, snapshot?.storage, "diagnostics-storage")
}

@Composable
private fun DiagnosticMetric(label: Int, bytes: ULong?, tag: String) {
    Text(stringResource(label))
    Text(
        bytes?.toString() ?: stringResource(R.string.diagnostics_unavailable),
        modifier = Modifier.testTag(tag),
    )
}
