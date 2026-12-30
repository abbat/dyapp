package com.dyapp

internal enum class GroupMemberOperation {
    REMOVE,
    BAN,
    MAKE_ADMIN,
    MAKE_MEMBER,
}

internal data class GroupMemberActionRequest(
    val groupId: ByteArray,
    val target: String,
    val operation: GroupMemberOperation,
)
