package com.dyapp

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.key
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.res.stringResource
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.ui.text.input.KeyboardType

@Composable
internal fun GroupWriteEditor(state: GroupWriteState, submit: (GroupWriteInput) -> Unit) {
    val kind = state.kind ?: return
    if (state.submitted && kind != GroupWriteKind.JOIN && kind != GroupWriteKind.INVITE) return
    val opening = state.opening
    key(opening) {
        DisposableEffect(state, opening) { onDispose { state.retire(opening) } }
        val draft = remember { GroupWriteDraft() }
        val cancel = { state.cancel(opening) }
        val confirm = {
            val input = draft.input(kind)
            if (input != null && state.admit(opening)) submit(input)
        }
        GroupWriteFrame(kind, state, draft, cancel, confirm)
    }
}

@Composable
@Suppress("LongParameterList")
private fun GroupWriteFrame(
    kind: GroupWriteKind,
    state: GroupWriteState,
    draft: GroupWriteDraft,
    cancel: () -> Unit,
    confirm: () -> Unit,
) {
    AlertDialog(
        onDismissRequest = cancel,
        modifier = Modifier.testTag("group-action-dialog"),
        title = { Text(stringResource(groupWriteTitle(kind))) },
        text = { GroupWriteBody(kind, state, draft) },
        confirmButton = { GroupWriteConfirm(kind, state, cancel, confirm) },
        dismissButton = {
            if (!state.submitted) {
                TextButton(
                    cancel,
                    Modifier.testTag("group-action-cancel").applicationClick(cancel),
                    enabled = !state.busy,
                ) { Text(stringResource(R.string.search_cancel)) }
            }
        },
    )
}

@Composable
private fun GroupWriteConfirm(
    kind: GroupWriteKind,
    state: GroupWriteState,
    cancel: () -> Unit,
    confirm: () -> Unit,
) {
    val action = if (state.submitted) cancel else confirm
    val label = if (state.submitted) R.string.search_cancel else groupWriteTitle(kind)
    TextButton(
        action,
        Modifier.testTag("group-action-confirm").applicationClick(action),
        enabled = !state.busy,
    ) { Text(stringResource(label)) }
}

@Composable
private fun GroupWriteBody(kind: GroupWriteKind, state: GroupWriteState, draft: GroupWriteDraft) {
    Column(
        Modifier.verticalScroll(rememberScrollState()),
        verticalArrangement = Arrangement.spacedBy(Spacing.regular),
    ) {
        if (state.submitted) {
            GroupWriteSuccess(kind, state.inviteLink)
        } else {
            GroupWriteFields(kind, draft, !state.busy)
            draft.validation?.let {
                Text(stringResource(it), Modifier.testTag("group-action-validation"))
            }
            if (state.failed) {
                Text(
                    stringResource(R.string.groups_action_failed),
                    Modifier.testTag("group-action-failed"),
                )
            }
            if (state.busy) Text(stringResource(R.string.view_sending))
        }
    }
}

@Composable
private fun GroupWriteSuccess(kind: GroupWriteKind, inviteLink: String?) {
    val message = when (kind) {
        GroupWriteKind.CREATE, GroupWriteKind.ADD, GroupWriteKind.MEMBER -> return
        GroupWriteKind.JOIN -> R.string.groups_join_submitted
        GroupWriteKind.INVITE -> R.string.groups_invite_created
    }
    Text(stringResource(message), Modifier.testTag(GROUP_ACTION_SUCCESS))
    inviteLink?.let { link ->
        Text(link, Modifier.testTag("group-invite-link"))
        CopyButton(link, "group-invite-copy")
    }
}

private const val GROUP_ACTION_SUCCESS = "group-action-success"

private fun groupWriteTitle(kind: GroupWriteKind) = when (kind) {
    GroupWriteKind.CREATE -> R.string.groups_create
    GroupWriteKind.JOIN -> R.string.groups_join
    GroupWriteKind.INVITE -> R.string.groups_create_invite
    GroupWriteKind.ADD -> R.string.groups_add_member
    GroupWriteKind.MEMBER -> R.string.groups_members
}

@Composable
private fun GroupWriteFields(kind: GroupWriteKind, draft: GroupWriteDraft, enabled: Boolean) {
    when (kind) {
        GroupWriteKind.CREATE -> GroupCreateFields(draft, enabled)
        GroupWriteKind.JOIN -> GroupWriteField(
            "group-link",
            R.string.groups_invite_link,
            draft.first,
            { draft.first = it },
            enabled,
        )
        GroupWriteKind.INVITE -> GroupInviteFields(draft, enabled)
        GroupWriteKind.ADD -> GroupWriteField(
            "group-peer",
            R.string.groups_peer_id,
            draft.first,
            { draft.first = it },
            enabled,
        )
        GroupWriteKind.MEMBER -> Unit
    }
}

@Composable
private fun GroupCreateFields(draft: GroupWriteDraft, enabled: Boolean) {
    GroupWriteField("group-name", R.string.groups_name, draft.first, { draft.first = it }, enabled)
    GroupWriteField(
        "group-description",
        R.string.groups_description,
        draft.second,
        { draft.second = it },
        enabled,
    )
    GroupWriteField(
        "group-members",
        R.string.groups_initial_members,
        draft.members,
        { draft.members = it },
        enabled,
    )
    Caption(stringResource(R.string.groups_initial_members_hint))
}

@Composable
private fun GroupInviteFields(draft: GroupWriteDraft, enabled: Boolean) {
    GroupWriteField(
        "group-max-uses",
        R.string.groups_max_uses,
        draft.first,
        { draft.first = it },
        enabled,
        KeyboardOptions(keyboardType = KeyboardType.Number),
    )
    Row(
        Modifier.fillMaxWidth(),
        horizontalArrangement = Arrangement.SpaceBetween,
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(stringResource(R.string.groups_approval))
        Switch(
            draft.approval,
            { draft.approval = it },
            Modifier.testTag("group-approval"),
            enabled = enabled,
        )
    }
}

@Composable
@Suppress("LongParameterList")
private fun GroupWriteField(
    tag: String,
    label: Int,
    value: String,
    change: (String) -> Unit,
    enabled: Boolean,
    options: KeyboardOptions = KeyboardOptions.Default,
) {
    OutlinedTextField(
        value,
        change,
        Modifier.fillMaxWidth().testTag(tag),
        label = { Text(stringResource(label)) },
        enabled = enabled,
        keyboardOptions = options,
    )
}
