#if DEBUG && IOS_UI_FIXTURES
    @testable import DYApp
    import XCTest

    @MainActor
    func publishedGroupOwner() throws -> (ChatFeed, ChatFeed.Context, ChatIdentity) {
        let root = try identitySlotTestRoot()
        let store = IdentitySlotStore(root: root, legacyStore: .forSlot(UUID()))
        let created = try store.create()
        let candidate = IdentityCandidate(location: .slot(created.slot.id), state: .ready)
        try ChatTestPeer.prepareOwner(candidate, peer: created.peerId)
        let identity = ChatIdentity(candidate: candidate, peerId: created.peerId)
        let feed = ChatFeed()
        return (feed, feed.activate(identity), identity)
    }

    func awaitGroupMembership(_ peer: ChatTestPeer.Published, groupId: Data, signal: String) {
        awaitGroupState(peer, groupId: groupId, state: .member, signal: signal)
    }

    func awaitGroupState(
        _ peer: ChatTestPeer.Published, groupId: Data, state: GroupState, signal: String
    ) {
        try ChatTestPeer.retrying(signal) {
            _ = try peer.session.receive()
            try XCTAssertEqual(peer.session.group(groupId: groupId)?.state, state)
        }
    }

    func awaitGroupEpoch(_ peer: ChatTestPeer.Published, groupId: Data, epoch: UInt64) {
        try ChatTestPeer.retrying("the approval Commit") {
            _ = try peer.session.receive()
            let current = try peer.session.group(groupId: groupId)?.epoch ?? 0
            try XCTAssertTrue(current >= epoch)
        }
    }

    func awaitGroupRole(
        _ peer: ChatTestPeer.Published, groupId: Data, peerId: String, role: GroupRole
    ) {
        try ChatTestPeer.retrying("the role Commit") {
            _ = try peer.session.receive()
            try XCTAssertTrue(
                peer.session.groupMembers(groupId: groupId).contains {
                    $0.peerId == peerId && $0.role == role && $0.state == .member
                }
            )
        }
    }
#endif
