@testable import DYApp
import XCTest

final class NativeMediaCacheTests: XCTestCase {
    func testConfirmedClearPreservesBudgetPrivateNoteAndFavorite() throws {
        let root = try identitySlotTestRoot()
        let store = IdentitySlotStore(root: root, legacyStore: .forSlot(UUID()))
        let owner = try store.create()
        let other = try store.create()
        let id = owner.slot.id
        let folder = root.appendingPathComponent("profiles")
            .appendingPathComponent(id.uuidString.lowercased())
            .appendingPathComponent("originals", isDirectory: true)
        let original = folder.appendingPathComponent("fixture")
        let bytes = Data("cached original".utf8)

        do {
            let session = try store.registry.openChats(
                id: id.uuidString.lowercased(), expectedPeer: owner.peerId,
                store: PlatformKeyStore.forSlot(id).requiringExistingKey())
            let initial = try session.mediaCacheSettings()
            let budget = try session.changeMediaCache(edit: .budget(mib: "1.5"), confirmed: true)
            XCTAssertFalse(budget.confirmationRequired)
            XCTAssertEqual(budget.settings.state.enabled, initial.state.enabled)
            try session.setContactNote(peerId: other.peerId, note: "Private")
            try session.setFavorite(peerId: other.peerId, saving: true)
            try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
            try bytes.write(to: original)

            let pending = try session.changeMediaCache(edit: .clear, confirmed: false)
            XCTAssertTrue(pending.confirmationRequired)
            XCTAssertEqual(pending.settings.state.usedBytes, UInt64(bytes.count))
            XCTAssertEqual(try Data(contentsOf: original), bytes)
            let cleared = try session.changeMediaCache(edit: .clear, confirmed: true)
            XCTAssertFalse(cleared.confirmationRequired)
            XCTAssertEqual(cleared.settings.state.usedBytes, 0)
            XCTAssertFalse(FileManager.default.fileExists(atPath: original.path))
        }

        let reopened = try store.registry.openChats(
            id: id.uuidString.lowercased(), expectedPeer: owner.peerId,
            store: PlatformKeyStore.forSlot(id).requiringExistingKey())
        XCTAssertEqual(try reopened.mediaCacheSettings().limitMib, "1.5")
        XCTAssertEqual(try reopened.contactNote(peerId: other.peerId), "Private")
        XCTAssertTrue(try reopened.favoriteState(peerId: other.peerId))
    }
}
