@testable import DYApp
import Foundation
import XCTest

final class DeviceLinkTests: XCTestCase {
    func testDeviceLinkTransfersTheOwnerThroughTheLocalNode() throws {
        let owner = IdentitySlotStore(root: try identitySlotTestRoot())
        let receiver = IdentitySlotStore(root: try identitySlotTestRoot())
        let first = try owner.create()
        let source = try receiver.create()
        try activateLinkNetwork(in: owner, id: first.slot.id, peer: first.peerId)
        try activateLinkNetwork(in: receiver, id: source.slot.id, peer: source.peerId)
        let ownerID = first.slot.id.uuidString.lowercased()
        let sourceID = source.slot.id.uuidString.lowercased()
        let cancelled = try MobileLinkReceiver.start(
            registry: receiver.registry, id: sourceID, expectedPeer: source.peerId, wizard: false)
        XCTAssertEqual(cancelled.cancel(), .cancelled)
        XCTAssertEqual(try cancelled.poll(), .cancelled)
        XCTAssertNil(try cancelled.result())
        XCTAssertEqual(try receiver.slots(), [source.slot])

        let invitation = try MobileLinkReceiver.start(
            registry: receiver.registry, id: sourceID, expectedPeer: source.peerId, wizard: false)
        XCTAssertEqual(try invitation.poll(), .waiting)
        XCTAssertNil(try invitation.result())

        let qr = try invitation.qrMatrix()
        XCTAssertGreaterThan(qr.size, 0)
        XCTAssertEqual(qr.modules.count, Int(qr.size) * Int(qr.size))
        XCTAssertThrowsError(
            try MobileLinkApproval.prepare(
                registry: owner.registry, id: ownerID, expectedPeer: first.peerId,
                code: invitation.code() + "!"))
        XCTAssertNil(try invitation.result())

        let approval = try MobileLinkApproval.prepare(
            registry: owner.registry, id: ownerID, expectedPeer: first.peerId,
            code: invitation.code())
        XCTAssertEqual(approval.code(), invitation.code())
        try approval.confirmAndSend()
        XCTAssertEqual(try invitation.poll(), .completed)
        guard case let .installed(selection)? = try invitation.result() else {
            return XCTFail("The receiver did not retain the installation receipt")
        }
        let installed = try IdentityCandidate(native: selection.slot).location
        XCTAssertNotEqual(installed, .slot(source.slot.id))
        XCTAssertEqual(try receiver.open(installed).peerId(), first.peerId)
        XCTAssertEqual(try receiver.open(source.slot).peerId(), source.peerId)
        XCTAssertEqual(try owner.open(first.slot).peerId(), first.peerId)
        guard case let .ready(selected, peer) = try receiver.resolve() else {
            return XCTFail("The installed identity was not selected")
        }
        XCTAssertEqual(selected.location, installed)
        XCTAssertEqual(peer, first.peerId)
        let active = try activeNetwork(in: receiver, location: installed, peer: first.peerId)
        let original = try activeNetwork(
            in: receiver, location: .slot(source.slot.id), peer: source.peerId)
        XCTAssertEqual(active.seeds, original.seeds)
    }

    func testUnavailableRevocationEvidencePreservesTheLocalIdentity() throws {
        let root = try identitySlotTestRoot()
        let store = IdentitySlotStore(root: root)
        let created = try store.create()
        let location = IdentityLocation.slot(created.slot.id)
        let keyStore = PlatformKeyStore.forSlot(created.slot.id)
        _ = try store.registry.openChats(
            id: location.marker, expectedPeer: created.peerId,
            store: keyStore.requiringExistingKey())
        let directory = try MobileDeviceDirectory(
            registry: store.registry, id: location.marker, expectedPeer: created.peerId,
            store: keyStore.requiringExistingKey())
        XCTAssertThrowsError(try directory.revokedDevice())
        XCTAssertEqual(try store.open(location).peerId(), created.peerId)
        XCTAssertTrue(try keyStore.containsWrappingKey())
        XCTAssertEqual(try store.slots(), [created.slot])
    }

    private func activeNetwork(
        in store: IdentitySlotStore, location: IdentityLocation, peer: String
    ) throws -> NetworkSettings {
        try store.withIdentity(location, peerId: peer) { dir, _ in
            try XCTUnwrap(loadNetwork(dir: dir, file: .active))
        }
    }

    private func activateLinkNetwork(in store: IdentitySlotStore, id: UUID, peer: String) throws {
        let check = try ConnectionCheck.forSlot(
            registry: store.registry, id: id.uuidString.lowercased(), expectedPeer: peer)
        _ = try check.run(
            draft: NetworkSettings(seeds: ["127.0.0.1:33445"], name: ""), waitMs: 5_000)
        _ = try check.activate()
    }
}
