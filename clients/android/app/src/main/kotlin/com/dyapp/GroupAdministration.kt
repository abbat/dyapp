package com.dyapp

import androidx.compose.foundation.layout.Column
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.res.stringResource
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import uniffi.dyapp.GroupJoinRequest
import uniffi.dyapp.GroupView

@Composable
internal fun GroupAdministration(opened: Opened.Ready, group: GroupView, feed: ChatFeed) {
    val calls = remember(opened, group, feed) { GroupWriteCalls(opened, feed) }
    val invites = remember(calls) { GroupWriteState() }
    val managing by produceState<Result<Boolean>?>(null, calls, feed.version) {
        value = withContext(Dispatchers.IO) { calls.canManage(group.groupId) }
    }
    if (managing?.getOrNull() != true) return
    Column(Modifier.testTag("group-administration")) {
        TextButton(
            { invites.show(GroupWriteKind.INVITE) },
            Modifier.testTag("group-invite"),
            enabled = !invites.busy,
        ) { Text(stringResource(R.string.groups_create_invite)) }
        GroupMembers(opened, group, feed, calls, invites)
        GroupApprovals(calls, group, feed)
    }
    GroupWriteSubmission(invites, calls, group.groupId.clone())
}

@Composable
private fun GroupApprovals(calls: GroupWriteCalls, group: GroupView, feed: ChatFeed) {
    val pending by produceState<Result<List<GroupJoinRequest>>?>(null, calls, feed.version) {
        value = withContext(Dispatchers.IO) { calls.pending(group.groupId) }
    }
    if (pending?.exceptionOrNull() != null) {
        Text(stringResource(R.string.groups_action_failed), Modifier.testTag("group-pending-failed"))
    }
    GroupApprovalRows(pending?.getOrNull().orEmpty(), calls)
}

@Composable
private fun GroupApprovalRows(requests: List<GroupJoinRequest>, calls: GroupWriteCalls) {
    var approving by remember(calls) { mutableStateOf(false) }
    var failed by remember(calls) { mutableStateOf(false) }
    val scope = rememberCoroutineScope()
    if (requests.isNotEmpty()) Text(stringResource(R.string.groups_pending))
    for (request in requests) {
        GroupApprovalRow(request.requester(), !approving) {
            if (approving) return@GroupApprovalRow
            approving = true
            failed = false
            scope.launch {
                val result = withContext(Dispatchers.IO) { calls.approve(request) }
                approving = false
                failed = result.isFailure
            }
        }
    }
    if (approving) Text(stringResource(R.string.view_sending))
    if (failed) {
        Text(stringResource(R.string.groups_action_failed), Modifier.testTag("group-approval-failed"))
    }
}

@Composable
internal fun GroupApprovalRow(requester: String, enabled: Boolean, approve: () -> Unit) {
    TextButton(
        approve,
        Modifier.testTag("group-approve-${shortPeerId(requester)}"),
        enabled = enabled,
    ) { Text(stringResource(R.string.groups_approve_for, shortPeerId(requester))) }
}
