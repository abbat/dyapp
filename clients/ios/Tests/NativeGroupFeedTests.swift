#if DEBUG && IOS_UI_FIXTURES
    @testable import DYApp
    import XCTest

    @MainActor
    final class NativeGroupFeedTests: XCTestCase {
        func testCreatedGroupAppearsWithItsRealSystemEvent() async throws {
            let root = try identitySlotTestRoot()
            let store = IdentitySlotStore(root: root, legacyStore: .forSlot(UUID()))
            let created = try store.create()
            let candidate = IdentityCandidate(location: .slot(created.slot.id), state: .ready)
            try ChatTestPeer.prepareOwner(candidate, peer: created.peerId)
            let member = try ChatTestPeer.published()
            let identity = ChatIdentity(candidate: candidate, peerId: created.peerId)
            let feed = ChatFeed()
            let context = feed.activate(identity)
            let groupId = try await feed.call(context) {
                try $0.createGroupAndSubmit(
                    name: "Team",
                    description: "Native group",
                    members: [member.peer]
                )
            }.get()
            XCTAssertEqual(groupId.count, 16)
            await feed.read()
            let group = try XCTUnwrap(feed.groups.first)
            XCTAssertEqual(group.groupId, groupId)
            XCTAssertEqual(group.name, "Team")
            try ChatTestPeer.retrying("the initial group Welcome") {
                _ = try member.session.receive()
                try XCTAssertNotNil(member.session.group(groupId: groupId))
            }
            let snapshot = try await feed.groupSnapshot(group, in: context).get()
            XCTAssertTrue(snapshot.messages.isEmpty)
            XCTAssertTrue(snapshot.mentions.isEmpty)
            let event = try XCTUnwrap(snapshot.events.first)
            guard case .created = event.kind else {
                return XCTFail("Expected the real group-created event")
            }
            let createdLabel = NSLocalizedString("groups.event.created", comment: "")
            XCTAssertEqual(
                groupEventText(event),
                "\(groupPeerLabel(created.peerId)) \(createdLabel)"
            )
        }
    }
#endif
