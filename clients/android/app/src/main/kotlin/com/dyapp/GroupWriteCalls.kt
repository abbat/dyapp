package com.dyapp

import androidx.compose.runtime.Composable
import androidx.compose.runtime.rememberCoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import uniffi.dyapp.GroupJoinRequest
import uniffi.dyapp.GroupRole
import uniffi.dyapp.GroupState

internal class GroupWriteCalls(
    private val opened: Opened.Ready,
    private val feed: ChatFeed,
) {
    fun execute(input: GroupWriteInput, groupId: ByteArray? = null): Result<String?> = runCatching {
        RustBridge.withChats(opened) { session ->
            when (input) {
                is GroupWriteInput.Create -> {
                    session.createGroupAndSubmit(input.name, input.description, input.members)
                    null
                }
                is GroupWriteInput.Join -> {
                    session.joinGroupInvite(input.link)
                    null
                }
                is GroupWriteInput.Invite -> {
                    val id = requireNotNull(groupId) { "Invite needs a group" }
                    session.createGroupInvite(id, null, input.maxUses, input.approval).use { it.encode() }
                }
            }
        }
    }.also { feed.read() }

    fun canManage(groupId: ByteArray): Result<Boolean> = runCatching {
        RustBridge.withChats(opened) { session ->
            session.groupMembers(groupId).any {
                it.peerId == opened.peerId && it.state == GroupState.MEMBER &&
                    (it.role == GroupRole.OWNER || it.role == GroupRole.ADMIN)
            }
        }
    }

    fun pending(groupId: ByteArray): Result<List<GroupJoinRequest>> = runCatching {
        RustBridge.withChats(opened) { session ->
            session.pendingGroupJoinRequests().filter { it.groupId.contentEquals(groupId) }
        }
    }

    fun approve(request: GroupJoinRequest): Result<Unit> = runCatching {
        RustBridge.withChats(opened) { it.approveGroupJoinRequestAndSubmit(request) }
    }.also { feed.read() }
}

@Composable
internal fun GroupWriteSubmission(
    state: GroupWriteState,
    calls: GroupWriteCalls,
    groupId: ByteArray? = null,
) {
    val scope = rememberCoroutineScope()
    GroupWriteEditor(state) { input ->
        val opening = state.opening
        scope.launch {
            val result = withContext(Dispatchers.IO) { calls.execute(input, groupId) }
            state.complete(opening, result)
        }
    }
}
