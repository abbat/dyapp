@testable import DYApp
import XCTest

final class GroupMembersTests: XCTestCase {
    func testOwnerAndAdminOperationsFollowTheRoleMatrix() {
        let owner = testMember("ab", role: .owner)
        let admin = testMember("ab", role: .admin)
        let member = testMember("cd", role: .member)
        XCTAssertEqual(groupMemberOperations(member, own: owner), [.remove, .makeAdmin, .ban])
        XCTAssertEqual(groupMemberOperations(member, own: admin), [.remove])
        let promoted = testMember("cd", role: .admin)
        XCTAssertEqual(groupMemberOperations(promoted, own: owner), [.remove, .makeMember, .ban])
        XCTAssertEqual(groupMemberOperations(member, own: member), [])
        XCTAssertEqual(groupMemberOperations(owner, own: owner), [])
        let removed = testMember("cd", role: .member, state: .removed)
        XCTAssertEqual(groupMemberOperations(removed, own: owner), [])
    }

    func testAddDraftRequiresTheExactPeerId() {
        var draft = GroupWriteDraft()
        XCTAssertNil(draft.input(.add))
        XCTAssertEqual(draft.validation, "groups.peerRequired")
        let peer = String(repeating: "cd", count: 32)
        draft.first = " \(peer) "
        guard case .add(let peerId)? = draft.input(.add) else {
            return XCTFail("Expected an add input")
        }
        XCTAssertEqual(peerId, peer)
    }

    func testRoleAndStateLabelsUseCatalogueKeys() {
        XCTAssertEqual(memberRole(.owner), "groups.role.owner")
        XCTAssertEqual(memberRole(.admin), "groups.role.admin")
        XCTAssertEqual(memberRole(.member), "groups.role.member")
        XCTAssertEqual(memberState(.removed), "groups.state.removed")
        XCTAssertEqual(memberState(.banned), "groups.state.banned")
        XCTAssertEqual(memberOperationLabel(.makeAdmin), "groups.makeAdminFor")
        XCTAssertEqual(memberOperationLabel(.makeMember), "groups.makeMemberFor")
    }
}

private func testMember(
    _ id: String,
    role: GroupRole,
    state: GroupState = .member
) -> GroupMemberView {
    GroupMemberView(
        peerId: String(repeating: id, count: 32),
        role: role,
        state: state,
        source: .addedByMember,
        addedBy: nil,
        viaLink: nil,
        sinceEpoch: 1,
        displayName: nil,
        photo: nil
    )
}
