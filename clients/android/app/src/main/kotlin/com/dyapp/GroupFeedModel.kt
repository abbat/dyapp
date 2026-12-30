package com.dyapp

import uniffi.dyapp.ChatMessage
import uniffi.dyapp.GroupMentionView
import uniffi.dyapp.GroupSystemEvent
import uniffi.dyapp.GroupView

internal data class GroupSnapshot(
    val group: GroupView,
    val messages: List<ChatMessage>,
    val events: List<GroupSystemEvent>,
    val mentions: List<GroupMentionView>,
    val failed: Boolean = false,
)

internal class GroupFeedModel(
    private val opened: Opened.Ready,
    private val group: GroupView,
) {
    fun read(): GroupSnapshot {
        val (dir, key) = RustBridge.withKey(opened) { dir, key -> dir to key }
        val feed = uniffi.dyapp.GroupFeed(dir)
        return GroupSnapshot(
            group,
            feed.messages(key, group.groupId),
            feed.events(key, group.groupId),
            feed.mentions(key, group.groupId),
        )
    }
}
