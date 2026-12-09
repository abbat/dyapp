@testable import DYApp
import XCTest

final class NativeSavedStickerCollectionTests: XCTestCase {
    func testRealArchivesPageAndPersistAfterReopeningTheIdentity() throws {
        let template = try Data(
            contentsOf: XCTUnwrap(
                Bundle(for: Self.self).url(forResource: "sticker-pack", withExtension: "tar")))
        let original = Data("Android native cats".utf8)
        let manifestName = try XCTUnwrap(template.range(of: original))
        let root = try identitySlotTestRoot()
        let store = IdentitySlotStore(root: root, legacyStore: .forSlot(UUID()))
        let owner = try store.create()
        let successor = try store.create()
        let id = owner.slot.id
        var expected: [Data: String] = [:]
        do {
            let session = try open(store, id, owner.peerId)
            XCTAssertTrue(try session.savedStickerPacks(after: nil).entries.isEmpty)
            for number in 0..<33 {
                let name = String(format: "Fixture native %04d", number)
                let bytes = Data(name.utf8)
                XCTAssertEqual(bytes.count, original.count, "The TAR member size is fixed")
                var archive = template
                archive.replaceSubrange(manifestName, with: bytes)
                let imported = try session.importStickerPack(archive: archive)
                XCTAssertTrue(imported.added)
                XCTAssertNil(expected.updateValue(name, forKey: imported.packId))
            }
            XCTAssertThrowsError(try session.importStickerPack(archive: Data([1, 2, 3])))
            try assertCollection(session, expected: expected)
        }

        let reopened = IdentitySlotStore(root: root, legacyStore: .forSlot(UUID()))
        let removeID = try assertReopenedSecondPage(
            reopened, ownerID: id, peer: owner.peerId,
            expected: expected)
        do {
            let operation = try reopened.registry.operation(
                id: id.uuidString.lowercased(), expectedPeer: owner.peerId)
            XCTAssertTrue(try operation.removeSavedStickerPack(packId: removeID))
            XCTAssertFalse(try operation.removeSavedStickerPack(packId: removeID))
        }
        expected.removeValue(forKey: removeID)
        try assertCollection(try open(reopened, id, owner.peerId), expected: expected)
        let other = try open(reopened, successor.slot.id, successor.peerId)
        XCTAssertTrue(try other.savedStickerPacks(after: nil).entries.isEmpty)
    }

    @MainActor
    func testRetiredStickerPickerRefusesImportAndRemoveAfterOwnerChanges() async throws {
        let root = try identitySlotTestRoot()
        let store = IdentitySlotStore(root: root, legacyStore: .forSlot(UUID()))
        let first = try store.create()
        let second = try store.create()
        let oldIdentity = ChatIdentity(
            candidate: IdentityCandidate(location: .slot(first.slot.id), state: .ready),
            peerId: first.peerId)
        let successor = ChatIdentity(
            candidate: IdentityCandidate(location: .slot(second.slot.id), state: .ready),
            peerId: second.peerId)
        let url = try XCTUnwrap(
            Bundle(for: Self.self).url(forResource: "sticker-pack", withExtension: "tar"))
        let pack = try open(store, second.slot.id, second.peerId)
            .importStickerPack(archive: Data(contentsOf: url)).packId
        let feed = ChatFeed()
        let picker = StickerImportSection(feed: feed, context: feed.activate(oldIdentity))
        feed.activate(successor)

        let importResult = await picker.importArchive(url)
        let removeResult = await picker.removePack(pack)
        XCTAssertNil(importResult)
        XCTAssertNil(removeResult)
        feed.activate(oldIdentity)
        let reopenedResult = await picker.importArchive(url)
        XCTAssertNil(
            reopenedResult, "A new opening of the same identity cannot revive an old picker")
        XCTAssertTrue(
            try open(store, first.slot.id, first.peerId)
                .savedStickerPacks(after: nil).entries.isEmpty)
        let successorPage = try open(store, second.slot.id, second.peerId).savedStickerPacks(
            after: nil)
        XCTAssertEqual(successorPage.entries.map(\.packId), [pack])
    }

    private func open(_ store: IdentitySlotStore, _ id: UUID, _ peer: String) throws -> ChatSession
    {
        try store.registry.openChats(
            id: id.uuidString.lowercased(), expectedPeer: peer,
            store: PlatformKeyStore.forSlot(id).requiringExistingKey())
    }

    private func assertReopenedSecondPage(
        _ store: IdentitySlotStore, ownerID: UUID, peer: String, expected: [Data: String]
    ) throws -> Data {
        let session = try open(store, ownerID, peer)
        try assertCollection(session, expected: expected)
        let first = try session.savedStickerPacks(after: nil)
        let second = try session.savedStickerPacks(after: XCTUnwrap(first.next))
        XCTAssertEqual(second.entries.count, 1)
        let entry = try XCTUnwrap(second.entries.first)
        let opened = try session.savedStickerPage(packId: entry.packId, after: 0)
        XCTAssertEqual(opened.name, expected[entry.packId])
        XCTAssertEqual(opened.entries.map(\.emoji), ["\u{1F63A}"])
        XCTAssertNil(opened.next)
        return entry.packId
    }

    private func assertCollection(_ session: ChatSession, expected: [Data: String]) throws {
        let first = try session.savedStickerPacks(after: nil)
        var entries = first.entries
        if expected.count > 32 {
            XCTAssertEqual(entries.count, 32)
            let next = try XCTUnwrap(first.next)
            XCTAssertEqual(next, entries.last?.packId)
            let second = try session.savedStickerPacks(after: next)
            XCTAssertNil(second.next)
            entries += second.entries
        } else {
            XCTAssertNil(first.next)
        }
        let sorted = expected.keys.sorted { $0.lexicographicallyPrecedes($1) }
        XCTAssertEqual(entries.map(\.packId), sorted)
        for entry in entries {
            guard case let .ready(name, _) = entry.state else {
                XCTFail("Could not read a saved pack")
                continue
            }
            XCTAssertEqual(name, expected[entry.packId])
        }
    }
}
