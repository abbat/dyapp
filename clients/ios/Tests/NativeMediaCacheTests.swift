@testable import DYApp
import XCTest

final class NativeMediaCacheTests: XCTestCase {
    func testDiagnosticReadsUseTheOpenedIdentity() throws {
        let root = try identitySlotTestRoot()
        let store = IdentitySlotStore(root: root, legacyStore: .forSlot(UUID()))
        let owner = try store.create()
        let other = try store.create()
        for active in [owner, other, owner] {
            let id = active.slot.id
            let marker = id.uuidString.lowercased()
            let session = try store.registry.openChats(
                id: marker, expectedPeer: active.peerId,
                store: PlatformKeyStore.forSlot(id).requiringExistingKey())
            let folder = root.appendingPathComponent("profiles").appendingPathComponent(marker)
            let manager = FileManager.default
            let bytes = try ["client.db", "client.db-wal", "client.db-shm"].reduce(UInt64(0)) {
                let path = folder.appendingPathComponent($1).path
                guard manager.fileExists(atPath: path) else { return $0 }
                let attributes = try manager.attributesOfItem(atPath: path)
                return $0 + (try XCTUnwrap(attributes[.size] as? NSNumber)).uint64Value
            }
            XCTAssertGreaterThan(bytes, 0)
            XCTAssertEqual(session.messageStoreBytes(), bytes)
            XCTAssertNil(session.clientTraffic())
        }
    }

    func testLoopbackTrafficStaysWithTheIdentityThatProducedIt() throws {
        let root = try identitySlotTestRoot()
        let store = IdentitySlotStore(root: root, legacyStore: .forSlot(UUID()))
        let owner = try store.create()
        try receiveLoopbackTraffic(store, id: owner.slot.id, peer: owner.peerId)
        let measured = try XCTUnwrap(traffic(store, id: owner.slot.id, peer: owner.peerId))
        XCTAssertGreaterThan(measured.received, 0)
        XCTAssertGreaterThan(measured.sent, 0)

        let other = try store.create()
        XCTAssertNil(try traffic(store, id: other.slot.id, peer: other.peerId))
        try store.select(.slot(owner.slot.id))
        let restored = try XCTUnwrap(traffic(store, id: owner.slot.id, peer: owner.peerId))
        XCTAssertEqual(restored.received, measured.received)
        XCTAssertEqual(restored.sent, measured.sent)
    }

    private func receiveLoopbackTraffic(_ store: IdentitySlotStore, id: UUID, peer: String) throws {
        let checker = try ConnectionCheck.forSlot(
            registry: store.registry, id: id.uuidString.lowercased(), expectedPeer: peer)
        let rows = try checker.run(
            draft: NetworkSettings(seeds: ["127.0.0.1:33445"], name: ""), waitMs: 30_000)
        guard case .connected = try XCTUnwrap(rows.first) else {
            return XCTFail("The loopback search node did not answer: \(rows)")
        }
        _ = try checker.activate()
        let session = try store.registry.openChats(
            id: id.uuidString.lowercased(), expectedPeer: peer,
            store: PlatformKeyStore.forSlot(id).requiringExistingKey())
        // The fresh owner is unpublished. The signed-profile lookup still exchanges payloads.
        XCTAssertThrowsError(try session.receive()) { error in
            guard let core = error as? CoreError,
                case .Failed(message: "node replied NotFound") = core
            else {
                return XCTFail("Unexpected receive result: \(error)")
            }
        }
    }

    private func traffic(_ store: IdentitySlotStore, id: UUID, peer: String) throws
        -> ClientTraffic?
    {
        try store.registry.openChats(
            id: id.uuidString.lowercased(), expectedPeer: peer,
            store: PlatformKeyStore.forSlot(id).requiringExistingKey()
        ).clientTraffic()
    }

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

            try checkRefusals(session, original: original, bytes: bytes, folder: folder)

            let cleared = try session.changeMediaCache(edit: .clear, confirmed: true)
            XCTAssertFalse(cleared.confirmationRequired)
            XCTAssertEqual(cleared.settings.state.usedBytes, 0)
            XCTAssertFalse(FileManager.default.fileExists(atPath: original.path))

            let disable = ChatMediaCacheEdit.retention(enabled: false)
            let requested = try session.changeMediaCache(edit: disable, confirmed: false)
            XCTAssertTrue(requested.confirmationRequired)
            XCTAssertTrue(requested.settings.state.enabled)
            let disabled = try session.changeMediaCache(edit: disable, confirmed: true)
            XCTAssertFalse(disabled.confirmationRequired)
            XCTAssertFalse(disabled.settings.state.enabled)
            XCTAssertEqual(disabled.settings.limitMib, "1.5")
        }

        do {
            let reopened = try store.registry.openChats(
                id: id.uuidString.lowercased(), expectedPeer: owner.peerId,
                store: PlatformKeyStore.forSlot(id).requiringExistingKey())
            XCTAssertEqual(try reopened.mediaCacheSettings().limitMib, "1.5")
            XCTAssertFalse(try reopened.mediaCacheSettings().state.enabled)
            XCTAssertEqual(try reopened.contactNote(peerId: other.peerId), "Private")
            XCTAssertTrue(try reopened.favoriteState(peerId: other.peerId))
        }

        let otherID = other.slot.id
        let otherSession = try store.registry.openChats(
            id: otherID.uuidString.lowercased(), expectedPeer: other.peerId,
            store: PlatformKeyStore.forSlot(otherID).requiringExistingKey())
        XCTAssertNotEqual(try otherSession.mediaCacheSettings().limitMib, "1.5")
    }
    private func checkRefusals(
        _ session: ChatSession, original: URL, bytes: Data, folder: URL
    ) throws {
        let pending = try session.changeMediaCache(edit: .clear, confirmed: false)
        XCTAssertTrue(pending.confirmationRequired)
        XCTAssertEqual(pending.settings.state.usedBytes, UInt64(bytes.count))
        XCTAssertEqual(try Data(contentsOf: original), bytes)
        XCTAssertThrowsError(
            try session.changeMediaCache(edit: .budget(mib: "0.5"), confirmed: true)
        ) { error in
            guard case ChatMediaCacheError.InvalidLimit = error else {
                return XCTFail("Expected a typed invalid cache limit, got \(error)")
            }
        }
        XCTAssertEqual(try session.mediaCacheSettings().limitMib, "1.5")
        XCTAssertEqual(try Data(contentsOf: original), bytes)

        let unexpected = folder.appendingPathComponent("unexpected", isDirectory: true)
        try FileManager.default.createDirectory(
            at: unexpected, withIntermediateDirectories: false)
        XCTAssertThrowsError(try session.changeMediaCache(edit: .clear, confirmed: true)) {
            error in
            guard case ChatMediaCacheError.Failed = error else {
                return XCTFail("Expected a typed cache backend failure, got \(error)")
            }
        }
        XCTAssertThrowsError(try session.mediaCacheSettings())
        try FileManager.default.removeItem(at: unexpected)
        XCTAssertEqual(try session.mediaCacheSettings().state.usedBytes, UInt64(bytes.count))
    }
}
