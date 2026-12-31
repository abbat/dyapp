package com.dyapp

import uniffi.dyapp.ChatMessage
import uniffi.dyapp.GroupEventKind
import uniffi.dyapp.GroupMentionView
import uniffi.dyapp.GroupState
import uniffi.dyapp.GroupSystemEvent
import uniffi.dyapp.GroupView

internal fun testGroup(name: String) = GroupView(
    groupId = ByteArray(16) { 7 },
    state = GroupState.MEMBER,
    epoch = 2uL,
    name = name,
    description = "Description",
    avatar = null,
    pinnedAuthor = null,
    pinnedMessage = null,
    permissions = 0u,
    muted = false,
    favorite = false,
)

private fun testMessage(actor: String) = ChatMessage(
    groupId = ByteArray(16) { 7 },
    author = actor,
    id = ByteArray(16) { 9 },
    text = "hello",
    edited = false,
    deleted = false,
    unread = false,
    forwarded = false,
    delivery = null,
    read = false,
    sentAtMs = null,
    reactions = emptyList(),
)

private fun testEvent(actor: String) = GroupSystemEvent(
    kind = GroupEventKind.Created,
    actor = actor,
    target = null,
    epoch = 2uL,
    eventOrder = 1L,
    afterArrival = 0uL,
    atMs = 1L,
    detail = null,
)

internal fun testGroupSnapshot(name: String): GroupSnapshot {
    val actor = "ab".repeat(32)
    return GroupSnapshot(
        testGroup(name),
        listOf(testMessage(actor)),
        listOf(testEvent(actor)),
        listOf(GroupMentionView(actor, ByteArray(16) { 9 }, true)),
    )
}
