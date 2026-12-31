#if DEBUG && IOS_UI_FIXTURES
    @testable import DYApp
    import XCTest

    private struct NativeMembershipFixture {
        let feed: ChatFeed
        let context: ChatFeed.Context
        let ordinary: ChatTestPeer.Published
        let admin: ChatTestPeer.Published
        let added: ChatTestPeer.Published
        let groupId: Data
    }

    @MainActor
    final class NativeMemberManagementTests: XCTestCase {
        func testAddRemoveBanAndRoleChangesReachRealPeersWithExactAuthority() async throws {
            let (feed, context, _) = try publishedGroupOwner()
            let ordinary = try ChatTestPeer.published()
            let admin = try ChatTestPeer.published()
            _ = try await feed.execute(
                .create(
                    name: "Managed",
                    description: "Native membership",
                    members: [ordinary.peer, admin.peer]
                ),
                groupId: nil,
                in: context
            ).get()
            let group = try XCTUnwrap(feed.groups.first)
            let groupId = group.groupId
            try awaitGroupMembership(ordinary, groupId: groupId, signal: "the ordinary Welcome")
            try awaitGroupMembership(admin, groupId: groupId, signal: "the admin Welcome")
            try await feed.changeGroupMember(
                GroupMemberActionRequest(
                    groupId: groupId,
                    target: admin.peer,
                    operation: .makeAdmin
                ),
                in: context
            ).get()
            try awaitGroupRole(admin, groupId: groupId, peerId: admin.peer, role: .admin)
            let added = try ChatTestPeer.published()
            try await exerciseMembershipChanges(
                NativeMembershipFixture(
                    feed: feed,
                    context: context,
                    ordinary: ordinary,
                    admin: admin,
                    added: added,
                    groupId: groupId
                )
            )
        }

        private func exerciseMembershipChanges(_ fixture: NativeMembershipFixture) async throws {
            let (feed, _, ordinary, admin, added, groupId) = (
                fixture.feed,
                fixture.context,
                fixture.ordinary,
                fixture.admin,
                fixture.added,
                fixture.groupId
            )
            try admin.session.addGroupMemberAndSubmit(groupId: groupId, peerId: added.peer)
            try awaitGroupMembership(added, groupId: groupId, signal: "the added Welcome")
            XCTAssertThrowsError(
                try admin.session.setGroupMemberRoleAndSubmit(
                    groupId: groupId, target: added.peer, role: .admin)
            )
            XCTAssertThrowsError(
                try added.session.banGroupMemberAndSubmit(groupId: groupId, target: admin.peer)
            )
            try admin.session.removeGroupMemberAndSubmit(groupId: groupId, target: ordinary.peer)
            try awaitGroupState(
                ordinary,
                groupId: groupId,
                state: .removed,
                signal: "the removal Commit"
            )
            XCTAssertThrowsError(
                try added.session.removeGroupMemberAndSubmit(
                    groupId: groupId,
                    target: feed.me ?? ""
                )
            )
            try await exerciseOwnerChanges(fixture)
        }

        private func exerciseOwnerChanges(_ fixture: NativeMembershipFixture) async throws {
            let (feed, context, ordinary, admin, added, groupId) = (
                fixture.feed,
                fixture.context,
                fixture.ordinary,
                fixture.admin,
                fixture.added,
                fixture.groupId
            )
            try await feed.changeGroupMember(
                GroupMemberActionRequest(
                    groupId: groupId,
                    target: admin.peer,
                    operation: .makeMember
                ),
                in: context
            ).get()
            try awaitGroupRole(admin, groupId: groupId, peerId: admin.peer, role: .member)
            let currentEpoch = try await feed.call(context) {
                try $0.group(groupId: groupId)?.epoch ?? 0
            }.get()
            let banEpoch = currentEpoch + 1
            try await feed.changeGroupMember(
                GroupMemberActionRequest(groupId: groupId, target: admin.peer, operation: .ban),
                in: context
            ).get()
            try awaitGroupState(admin, groupId: groupId, state: .banned, signal: "the ban Commit")
            try awaitGroupEpoch(added, groupId: groupId, epoch: banEpoch)
            XCTAssertEqual(try added.session.group(groupId: groupId)?.state, .member)
            let replay = await feed.changeGroupMember(
                GroupMemberActionRequest(
                    groupId: groupId,
                    target: ordinary.peer,
                    operation: .remove
                ),
                in: context
            )
            guard case .failure = replay else {
                return XCTFail("Removal replay must be refused")
            }
        }
    }
#endif
