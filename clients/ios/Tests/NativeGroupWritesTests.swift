#if DEBUG && IOS_UI_FIXTURES
    @testable import DYApp
    import XCTest

    @MainActor
    final class NativeGroupWritesTests: XCTestCase {
        func testCreateInviteApprovalAndMembershipReachRealNativeClients() async throws {
            let (feed, context, identity) = try publishedOwner()
            let member = try ChatTestPeer.published()
            _ = try await feed.execute(
                .create(name: "Team", description: "Native group", members: [member.peer]),
                groupId: nil,
                in: context
            ).get()
            let group = try XCTUnwrap(feed.groups.first)
            XCTAssertEqual(group.groupId.count, 16)
            try awaitMembership(member, groupId: group.groupId, signal: "the initial Welcome")

            let joiner = try ChatTestPeer.published()
            let link = try XCTUnwrap(
                try await feed.execute(
                    .invite(maxUses: nil, approval: true), groupId: group.groupId, in: context
                ).get()
            )
            let requestId = try joiner.session.joinGroupInvite(link: link)
            XCTAssertEqual(requestId.count, 16)
            let request = try awaitRequest(identity, groupId: group.groupId, requestId: requestId)
            let memberEpoch = try XCTUnwrap(member.session.group(groupId: group.groupId)).epoch
            try await feed.approveGroupJoinRequest(request, in: context).get()
            try awaitMembership(joiner, groupId: group.groupId, signal: "the approved Welcome")
            try awaitEpoch(member, groupId: group.groupId, epoch: memberEpoch + 1)
            XCTAssertEqual(try joiner.session.groups().map(\.groupId), [group.groupId])
            XCTAssertThrowsError(
                try joiner.session.createGroupInvite(
                    groupId: group.groupId, expiresAtMs: nil, maxUses: nil, approval: true
                )
            )
            let replay = await feed.approveGroupJoinRequest(request, in: context)
            guard case .failure = replay else {
                return XCTFail("Approval replay must be refused")
            }
        }

        private func publishedOwner() throws -> (ChatFeed, ChatFeed.Context, ChatIdentity) {
            let root = try identitySlotTestRoot()
            let store = IdentitySlotStore(root: root, legacyStore: .forSlot(UUID()))
            let created = try store.create()
            let candidate = IdentityCandidate(location: .slot(created.slot.id), state: .ready)
            try ChatTestPeer.prepareOwner(candidate, peer: created.peerId)
            let identity = ChatIdentity(candidate: candidate, peerId: created.peerId)
            let feed = ChatFeed()
            return (feed, feed.activate(identity), identity)
        }

        private func awaitMembership(
            _ peer: ChatTestPeer.Published, groupId: Data, signal: String
        ) throws {
            try ChatTestPeer.retrying(signal) {
                _ = try peer.session.receive()
                try require(peer.session.group(groupId: groupId)?.state == .member)
            }
        }

        private func awaitEpoch(
            _ peer: ChatTestPeer.Published, groupId: Data, epoch: UInt64
        ) throws {
            try ChatTestPeer.retrying("the approval Commit") {
                _ = try peer.session.receive()
                let current = try peer.session.group(groupId: groupId)?.epoch ?? 0
                try require(current >= epoch)
            }
        }

        private func awaitRequest(
            _ identity: ChatIdentity, groupId: Data, requestId: Data
        ) throws -> GroupJoinRequest {
            var request: GroupJoinRequest?
            try ChatTestPeer.retrying("the authenticated group join request") {
                _ = try RustBridge.withChats(identity) { try $0.receive() }
                request = try RustBridge.withChats(identity) {
                    try $0.pendingGroupJoinRequests().first {
                        $0.groupId == groupId && $0.requestId == requestId
                    }
                }
                try require(request != nil)
            }
            return try XCTUnwrap(request)
        }
    }
#endif
