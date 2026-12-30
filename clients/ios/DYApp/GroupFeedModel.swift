import Foundation

struct GroupSnapshot {
    let group: GroupView
    let messages: [ChatMessage]
    let events: [GroupSystemEvent]
    let mentions: [GroupMentionView]
}

extension ChatFeed {
    func groupSnapshot(
        _ group: GroupView, in context: Context
    ) async -> Result<GroupSnapshot, Error> {
        let identity = context.identity
        return await ForegroundChatIO.perform {
            Result {
                try RustBridge.chatsLock.withLock {
                    try RustBridge.withIdentity(
                        identity.candidate,
                        peerId: identity.peerId
                    ) { dir, key in
                        let feed = GroupFeed(dir: dir)
                        return try GroupSnapshot(
                            group: group,
                            messages: feed.messages(key: key, groupId: group.groupId),
                            events: feed.events(key: key, groupId: group.groupId),
                            mentions: feed.mentions(key: key, groupId: group.groupId)
                        )
                    }
                }
            }
        }
    }
}
