@testable import DYApp
import XCTest

@MainActor
final class GroupWriteStateTests: XCTestCase {
    func testRetiredAndReplacedOpeningsRejectLateCompletions() {
        let state = GroupWriteState()
        state.show(.join)
        let retired = state.opening
        XCTAssertTrue(state.admit(retired))
        state.retire(retired)
        state.complete(retired, result: .success(nil))
        XCTAssertNil(state.kind)
        XCTAssertFalse(state.submitted)

        state.show(.invite)
        let replaced = state.opening
        XCTAssertTrue(state.admit(replaced))
        state.retire(replaced)
        state.show(.create)
        state.complete(replaced, result: .success("secret"))
        XCTAssertEqual(state.kind, .create)
        XCTAssertNil(state.inviteLink)
        XCTAssertFalse(state.submitted)
    }

    func testFailureRetryAndInviteCompletionAreSerialized() {
        let state = GroupWriteState()
        state.show(.invite)
        let opening = state.opening
        XCTAssertTrue(state.admit(opening))
        XCTAssertFalse(state.admit(opening))
        state.complete(opening, result: .failure(CoreError.Failed(message: "network")))
        XCTAssertTrue(state.failed)
        XCTAssertEqual(state.kind, .invite)
        XCTAssertTrue(state.admit(opening))
        state.complete(opening, result: .success("invite"))
        XCTAssertEqual(state.inviteLink, "invite")
        XCTAssertTrue(state.submitted)
        XCTAssertFalse(state.admit(opening))
    }

    func testCreateSuccessClosesItsOpening() {
        let state = GroupWriteState()
        state.show(.create)
        let opening = state.opening
        XCTAssertTrue(state.admit(opening))
        state.complete(opening, result: .success(nil))
        XCTAssertNil(state.kind)
        XCTAssertFalse(state.busy)
    }

    func testDraftValidatesAndTrimsInputs() {
        var create = GroupWriteDraft()
        create.first = " Team "
        create.second = " Description "
        create.members = "ab cd\nab"
        guard case .create(let name, let description, let members)? = create.input(.create) else {
            return XCTFail("Expected a create input")
        }
        XCTAssertEqual(name, "Team")
        XCTAssertEqual(description, "Description")
        XCTAssertEqual(members, ["ab", "cd", "ab"])

        var join = GroupWriteDraft()
        XCTAssertNil(join.input(.join))
        XCTAssertEqual(join.validation, "groups.inviteRequired")
        var invite = GroupWriteDraft()
        invite.first = "0"
        XCTAssertNil(invite.input(.invite))
        XCTAssertEqual(invite.validation, "groups.maxUsesInvalid")
        invite.first = "3"
        guard case .invite(let uses, let approval)? = invite.input(.invite) else {
            return XCTFail("Expected an invite input")
        }
        XCTAssertEqual(uses, 3)
        XCTAssertTrue(approval)
    }

    func testCopyInviteUsesTheExactClipboardValue() {
        let previous = UIPasteboard.general.string
        defer { UIPasteboard.general.string = previous }
        copyGroupInvite("invite")
        XCTAssertEqual(UIPasteboard.general.string, "invite")
    }
}
