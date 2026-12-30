package com.dyapp

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue

internal class GroupWriteDraft {
    var first by mutableStateOf("")
    var second by mutableStateOf("")
    var members by mutableStateOf("")
    var approval by mutableStateOf(true)
    var validation by mutableStateOf<Int?>(null)
        private set

    fun input(kind: GroupWriteKind): GroupWriteInput? = when (kind) {
        GroupWriteKind.CREATE -> create()
        GroupWriteKind.JOIN -> join()
        GroupWriteKind.INVITE -> invite()
        GroupWriteKind.ADD -> add()
        GroupWriteKind.MEMBER -> null
    }

    private fun create(): GroupWriteInput? {
        val name = first.trim()
        if (name.isEmpty()) return invalid(R.string.groups_name_required)
        validation = null
        return GroupWriteInput.Create(
            name,
            second.trim(),
            members.split(Regex("\\s+")).filter(String::isNotBlank),
        )
    }

    private fun join(): GroupWriteInput? {
        val link = first.trim()
        if (link.isEmpty()) return invalid(R.string.groups_invite_required)
        validation = null
        return GroupWriteInput.Join(link)
    }

    private fun add(): GroupWriteInput? {
        val peerId = first.trim()
        if (peerId.isEmpty()) return invalid(R.string.groups_peer_required)
        validation = null
        return GroupWriteInput.Add(peerId)
    }

    private fun invite(): GroupWriteInput? {
        val uses = first.toUIntOrNull()?.takeIf { it > 0u }
        if (first.isNotBlank() && uses == null) return invalid(R.string.groups_max_uses_invalid)
        validation = null
        return GroupWriteInput.Invite(uses, approval)
    }

    private fun invalid(message: Int): GroupWriteInput? {
        validation = message
        return null
    }
}
