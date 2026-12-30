package com.dyapp

internal sealed interface GroupWriteInput {
    data class Create(
        val name: String,
        val description: String,
        val members: List<String>,
    ) : GroupWriteInput

    data class Join(val link: String) : GroupWriteInput

    data class Add(val peerId: String) : GroupWriteInput

    data class Invite(val maxUses: UInt?, val approval: Boolean) : GroupWriteInput
}
