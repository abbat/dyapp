package com.dyapp

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.input.TextFieldLineLimits
import androidx.compose.foundation.text.input.TextFieldState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.OutlinedTextFieldDefaults
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.SemanticsPropertyKey
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.DialogProperties

internal val ownerCodeScroll = SemanticsPropertyKey<() -> Int>("OwnerCodeScroll")

@Composable
@PrototypeKey("owner-code")
internal fun LinkApprovalDialog(session: LinkApprovalSession, identity: String, dismiss: () -> Unit) {
    val view by session.state.collectAsState()
    val draft = remember(session) { TextFieldState() }
    AlertDialog(
        onDismissRequest = dismiss,
        modifier = Modifier.imePadding().testTag("owner-dialog"),
        properties = DialogProperties(decorFitsSystemWindows = false),
        title = if (view.opening == null) {
            null
        } else {
            { Text(stringResource(view.titleResource)) }
        },
        text = { LinkApprovalBody(session, view, identity, draft) },
        confirmButton = { LinkApprovalSubmit(session, view, draft.text.toString()) },
        dismissButton = { LinkApprovalDismiss(view, dismiss) }
    )
}

private val LinkApprovalViewState.titleResource: Int
    get() = when {
        delivery?.result?.isSuccess == true -> R.string.owner_sent_title
        opening != null -> R.string.owner_confirm_title
        else -> R.string.owner_link
    }

@Composable
private fun LinkApprovalBody(
    session: LinkApprovalSession,
    view: LinkApprovalViewState,
    identity: String,
    draft: TextFieldState
) {
    val scroll = key(view.opening) { rememberScrollState() }
    BoxWithConstraints {
        val viewportHeight = maxHeight
        Column(Modifier.testTag("owner-body").verticalScroll(scroll), Arrangement.spacedBy(12.dp)) {
            val opening = view.opening
            if (opening == null) {
                Text(stringResource(view.titleResource), style = MaterialTheme.typography.headlineSmall)
                LinkApprovalInput(session, view, draft, viewportHeight)
            } else {
                DeviceIdentifier(identity, "owner-identity", R.string.owner_identity)
                DeviceIdentifier(opening.code, "owner-recipient", R.string.owner_code_label)
                Text(stringResource(R.string.owner_confirm_text), Modifier.testTag("owner-consequences"))
                Text(stringResource(R.string.owner_confirm_warn), Modifier.testTag("owner-possession"))
            }
            LinkApprovalOutcome(view)
        }
    }
}

@Composable
private fun LinkApprovalInput(
    session: LinkApprovalSession,
    view: LinkApprovalViewState,
    draft: TextFieldState,
    viewportHeight: Dp
) {
    Text(stringResource(R.string.owner_intro))
    val label = stringResource(R.string.owner_code_label)
    val scroll = rememberScrollState()
    Text(label)
    OutlinedTextField(
        state = draft,
        // The real IME and font scale can leave less room than four intrinsic text lines.
        // Keep room for Material's padding when the title and footer nearly fill the dialog.
        // The outer body remains scrollable when its viewport is smaller than the field.
        modifier = Modifier.fillMaxWidth()
            .heightIn(max = maxOf(viewportHeight, OutlinedTextFieldDefaults.MinHeight))
            .semantics {
                contentDescription = label
                this[ownerCodeScroll] = { scroll.value }
            }
            .testTag("owner-code-input"),
        enabled = !view.busy && !view.retired,
        scrollState = scroll,
        lineLimits = TextFieldLineLimits.MultiLine(minHeightInLines = 4, maxHeightInLines = 4),
        inputTransformation = {
            val current = session.state.value
            if (current.busy || current.retired) revertAllChanges()
        }
    )
}
