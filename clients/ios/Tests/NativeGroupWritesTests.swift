#if DEBUG && IOS_UI_FIXTURES
    @testable import DYApp
    import XCTest

    @MainActor
    final class NativeGroupWritesTests: XCTestCase {
        func testCreateInviteApprovalAndMembershipReachRealNativeClients() async throws {
            let (feed, context, identity) = try publishedGroupOwner()
            let member = try ChatTestPeer.published()
            _ = try await feed.execute(
                .create(name: "Team", description: "Native group", members: [member.peer]),
                groupId: nil,
                in: context
            ).get()
            let group = try XCTUnwrap(feed.groups.first)
            XCTAssertEqual(group.groupId.count, 16)
            try awaitGroupMembership(member, groupId: group.groupId, signal: "the initial Welcome")

            let joiner = try ChatTestPeer.published()
            let inviteResult = try await feed.execute(
                .invite(maxUses: nil, approval: true), groupId: group.groupId, in: context
            ).get()
            let link = try XCTUnwrap(inviteResult)
            let requestId = try joiner.session.joinGroupInvite(link: link)
            XCTAssertEqual(requestId.count, 16)
            let request = try awaitRequest(identity, groupId: group.groupId, requestId: requestId)
            let memberEpoch = try XCTUnwrap(member.session.group(groupId: group.groupId)).epoch
            try await feed.approveGroupJoinRequest(request, in: context).get()
            try awaitGroupMembership(joiner, groupId: group.groupId, signal: "the approved Welcome")
            try awaitGroupEpoch(member, groupId: group.groupId, epoch: memberEpoch + 1)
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

        private func awaitRequest(
            _ identity: ChatIdentity, groupId: Data, requestId: Data
        ) throws -> GroupJoinRequest {
            var request: GroupJoinRequest?
            try ChatTestPeer.retrying("the authenticated group join request") {
                _ = try RustBridge.withChats(identity) { try $0.receive() }
                request = try RustBridge.withChats(identity) {
                    try $0.pendingGroupJoinRequests().first {
                        $0.groupId() == groupId && $0.requestId() == requestId
                    }
                }
                try XCTAssertNotNil(request)
            }
            return try XCTUnwrap(request)
        }
    }
#endif
