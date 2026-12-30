package com.dyapp

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue

internal enum class GroupWriteKind {
    CREATE,
    JOIN,
    INVITE,
    ADD,
    MEMBER,
}

internal class GroupWriteState {
    var kind by mutableStateOf<GroupWriteKind?>(null)
        private set
    var opening by mutableStateOf(Any())
        private set
    var busy by mutableStateOf(false)
        private set
    var failed by mutableStateOf(false)
        private set
    var submitted by mutableStateOf(false)
        private set
    var inviteLink by mutableStateOf<String?>(null)
        private set

    private fun current(expected: Any) = kind != null && opening === expected

    fun show(next: GroupWriteKind) {
        if (busy) return
        kind = next
        opening = Any()
        busy = false
        failed = false
        submitted = false
        inviteLink = null
    }

    fun cancel(expected: Any) {
        if (current(expected) && !busy) kind = null
    }

    fun retire(expected: Any) {
        if (!current(expected)) return
        kind = null
        busy = false
    }

    fun admit(expected: Any): Boolean {
        if (!current(expected) || busy || submitted) return false
        busy = true
        failed = false
        return true
    }

    fun complete(expected: Any, result: Result<String?>) {
        if (!current(expected) || !busy) return
        busy = false
        result.fold(
            onSuccess = { link ->
                submitted = true
                inviteLink = link
            },
            onFailure = { failed = true },
        )
    }
}
