@testable import DYApp
import XCTest

final class GroupTests: XCTestCase {
    func testGroupEventTextUsesTheTargetAndNeutralFallback() throws {
        let actor = String(repeating: "ab", count: 32)
        let target = String(repeating: "cd", count: 32)
        let shortActor = groupPeerLabel(actor)
        let shortTarget = groupPeerLabel(target)
        let cases: [(GroupEventKind, String)] = [
            (.created, NSLocalizedString("groups.event.created", comment: "")),
            (
                .memberAdded,
                String(
                    format: NSLocalizedString("groups.event.memberAdded", comment: ""),
                    shortTarget
                )
            ),
            (
                .memberRemoved,
                String(
                    format: NSLocalizedString("groups.event.memberRemoved", comment: ""),
                    shortTarget
                )
            ),
            (
                .memberBanned,
                String(
                    format: NSLocalizedString("groups.event.memberBanned", comment: ""),
                    shortTarget
                )
            ),
            (.neutral(99), NSLocalizedString("groups.event.neutral", comment: "")),
        ]
        for (kind, expectedAction) in cases {
            let event = GroupSystemEvent(
                kind: kind,
                actor: actor,
                target: target,
                epoch: 2,
                eventOrder: 1,
                afterArrival: 0,
                atMs: 1,
                detail: nil
            )
            XCTAssertEqual(groupEventText(event), "\(shortActor) \(expectedAction)")
        }
        XCTAssertEqual(shortActor, "@ababab")
        XCTAssertEqual(shortTarget, "@cdcdcd")
    }

    func testGroupEventWithoutTargetNamesTheActor() {
        let actor = String(repeating: "ab", count: 32)
        let event = GroupSystemEvent(
            kind: .created,
            actor: actor,
            target: nil,
            epoch: 2,
            eventOrder: 1,
            afterArrival: 0,
            atMs: 1,
            detail: nil
        )
        XCTAssertEqual(
            groupEventText(event),
            "\(groupPeerLabel(actor)) \(NSLocalizedString("groups.event.created", comment: ""))"
        )
    }
}
