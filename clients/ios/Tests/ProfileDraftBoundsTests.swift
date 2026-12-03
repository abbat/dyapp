@testable import DYApp
import Foundation
import XCTest

final class ProfileDraftBoundsTests: XCTestCase {
    func testOversizedDraftFailsBeforeMigrationOrDecode() throws {
        let root = try identitySlotTestRoot()
        let slot = try IdentitySlotStore(root: root).create()
        let candidate = IdentityCandidate(location: .slot(slot.slot.id), state: .ready)
        let draft = ProfileDraftStore(root: root, candidate: candidate, peerId: slot.peerId)
        let legacy = root.appendingPathComponent("profile-draft-\(slot.peerId).json")
        var data = Data("{}".utf8)
        data.append(Data(repeating: 32, count: 65_535))
        try data.write(to: legacy)
        XCTAssertThrowsError(try draft.load()) { error in
            XCTAssertEqual((error as? CocoaError)?.code, .fileReadCorruptFile)
        }
        XCTAssertFalse(FileManager.default.fileExists(atPath: draft.file.path))
        XCTAssertEqual(try Data(contentsOf: legacy), data)

        try data.write(to: draft.file)
        XCTAssertThrowsError(try draft.load()) { error in
            XCTAssertEqual((error as? CocoaError)?.code, .fileReadCorruptFile)
        }
        try Data(data.prefix(65_536)).write(to: draft.file)
        XCTAssertEqual(try draft.load(), [:])
    }
}
