package com.dyapp

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import uniffi.dyapp.GroupMemberView
import uniffi.dyapp.GroupRole
import uniffi.dyapp.GroupState
import uniffi.dyapp.GroupView

@Composable
@Suppress("LongParameterList")
internal fun GroupMembers(
    opened: Opened.Ready,
    group: GroupView,
    feed: ChatFeed,
    calls: GroupWriteCalls,
    writes: GroupWriteState,
) {
    val members by produceState<Result<List<GroupMemberView>>?>(null, calls, feed.version) {
        value = withContext(Dispatchers.IO) { calls.members(group.groupId) }
    }
    val actions = remember(calls) { GroupWriteState() }
    var request by remember(calls) { mutableStateOf<GroupMemberActionRequest?>(null) }
    TextButton(
        { writes.show(GroupWriteKind.ADD) },
        Modifier.testTag("group-add"),
        enabled = !writes.busy,
    ) { Text(stringResource(R.string.groups_add_member)) }
    GroupMemberRows(opened, group.groupId, members, actions) { request = it }
    GroupMemberActionSubmission(actions, request, calls)
}

@Composable
@Suppress("LongParameterList")
private fun GroupMemberRows(
    opened: Opened.Ready,
    groupId: ByteArray,
    result: Result<List<GroupMemberView>>?,
    actions: GroupWriteState,
    select: (GroupMemberActionRequest) -> Unit,
) {
    if (result?.exceptionOrNull() != null) {
        Text(stringResource(R.string.groups_action_failed), Modifier.testTag("group-members-failed"))
    }
    val members = result?.getOrNull().orEmpty()
    if (members.isEmpty()) return
    val own = members.firstOrNull { it.peerId == opened.peerId }
    Text(stringResource(R.string.groups_members))
    LazyColumn(Modifier.heightIn(max = 280.dp).testTag("group-members")) {
        items(members, key = { it.peerId }) { member ->
            GroupMemberRow(groupId, member, own, actions) {
                select(it)
                actions.show(GroupWriteKind.MEMBER)
            }
        }
    }
}

@Composable
@Suppress("LongParameterList")
internal fun GroupMemberRow(
    groupId: ByteArray,
    member: GroupMemberView,
    own: GroupMemberView?,
    actions: GroupWriteState,
    select: (GroupMemberActionRequest) -> Unit,
) {
    Column(Modifier.testTag("group-member-${shortPeerId(member.peerId)}")) {
        Text(member.displayName?.takeIf(String::isNotBlank) ?: shortPeerId(member.peerId))
        Caption("${stringResource(memberRole(member.role))} / ${stringResource(memberState(member.state))}")
        if (own != null) {
            val actionable = member.state == GroupState.MEMBER && member.peerId != own.peerId &&
                member.role != GroupRole.OWNER
            if (actionable) GroupMemberActions(groupId, member, own.role, actions, select)
        }
    }
}

@Composable
@Suppress("LongParameterList")
private fun GroupMemberActions(
    groupId: ByteArray,
    member: GroupMemberView,
    ownRole: GroupRole,
    actions: GroupWriteState,
    select: (GroupMemberActionRequest) -> Unit,
) {
    val target = member.peerId
    TextButton(
        { select(GroupMemberActionRequest(groupId.clone(), target, GroupMemberOperation.REMOVE)) },
        Modifier.testTag("group-remove-${shortPeerId(target)}"),
        enabled = !actions.busy,
    ) { Text(stringResource(R.string.groups_remove_for, shortPeerId(target))) }
    if (ownRole == GroupRole.OWNER) {
        val operation = if (member.role == GroupRole.ADMIN) {
            GroupMemberOperation.MAKE_MEMBER
        } else {
            GroupMemberOperation.MAKE_ADMIN
        }
        TextButton(
            { select(GroupMemberActionRequest(groupId.clone(), target, operation)) },
            Modifier.testTag("group-role-${shortPeerId(target)}"),
            enabled = !actions.busy,
        ) { Text(stringResource(memberOperationLabel(operation), shortPeerId(target))) }
        TextButton(
            { select(GroupMemberActionRequest(groupId.clone(), target, GroupMemberOperation.BAN)) },
            Modifier.testTag("group-ban-${shortPeerId(target)}"),
            enabled = !actions.busy,
        ) { Text(stringResource(R.string.groups_ban_for, shortPeerId(target))) }
    }
}

@Composable
private fun GroupMemberActionSubmission(
    state: GroupWriteState,
    request: GroupMemberActionRequest?,
    calls: GroupWriteCalls,
) {
    val scope = rememberCoroutineScope()
    GroupMemberActionEditor(state, request) { selected ->
        val opening = state.opening
        scope.launch {
            val result = withContext(Dispatchers.IO) { calls.change(selected) }
            state.complete(opening, result.map { null })
        }
    }
}

@Composable
internal fun GroupMemberActionEditor(
    state: GroupWriteState,
    request: GroupMemberActionRequest?,
    submit: (GroupMemberActionRequest) -> Unit,
) {
    if (request == null || state.kind == null || state.submitted) return
    val opening = state.opening
    key(opening, request) {
        DisposableEffect(state, opening) { onDispose { state.retire(opening) } }
        val cancel = { state.cancel(opening) }
        AlertDialog(
            onDismissRequest = cancel,
            modifier = Modifier.testTag("group-member-dialog"),
            title = { Text(stringResource(memberOperationLabel(request.operation), shortPeerId(request.target))) },
            text = { GroupMemberActionBody(state, request) },
            confirmButton = {
                TextButton(
                    { if (state.admit(opening)) submit(request) },
                    Modifier.testTag("group-member-confirm"),
                    enabled = !state.busy,
                ) { Text(stringResource(memberOperationLabel(request.operation), shortPeerId(request.target))) }
            },
            dismissButton = {
                TextButton(cancel, Modifier.testTag("group-member-cancel"), enabled = !state.busy) {
                    Text(stringResource(R.string.search_cancel))
                }
            },
        )
    }
}

@Composable
private fun GroupMemberActionBody(state: GroupWriteState, request: GroupMemberActionRequest) {
    Column {
        memberOperationPrompt(request.operation)?.let { Text(stringResource(it)) }
        Text(request.target, Modifier.testTag("group-member-target"))
        if (state.failed) {
            Text(stringResource(R.string.groups_action_failed), Modifier.testTag("group-member-failed"))
        }
        if (state.busy) Text(stringResource(R.string.view_sending))
    }
}

private fun memberOperationLabel(operation: GroupMemberOperation) = when (operation) {
    GroupMemberOperation.REMOVE -> R.string.groups_remove_for
    GroupMemberOperation.BAN -> R.string.groups_ban_for
    GroupMemberOperation.MAKE_ADMIN -> R.string.groups_make_admin_for
    GroupMemberOperation.MAKE_MEMBER -> R.string.groups_make_member_for
}

private fun memberOperationPrompt(operation: GroupMemberOperation) = when (operation) {
    GroupMemberOperation.REMOVE -> R.string.groups_remove_prompt
    GroupMemberOperation.BAN -> R.string.groups_ban_prompt
    GroupMemberOperation.MAKE_ADMIN, GroupMemberOperation.MAKE_MEMBER -> null
}
