@testable import DYApp
import Foundation
import XCTest

final class DeviceLinkTests: XCTestCase {
    func testComparisonRefusalsHaveDistinctLocalizedMessages() throws {
        let cases: [(LinkReviewError, String, Bool)] = [
            (.ReviewRequired, "linkReview.reviewRequired", true),
            (.PrivateStateReviewRequired, "linkReview.privateState", false),
            (.EnrollmentAuthorizationRequired, "linkReview.enrollment", false),
            (.Revoked, "linkReview.revoked", false),
            (.DeviceNotListed, "linkReview.deviceNotListed", false),
        ]
        for (error, key, refresh) in cases {
            let refusal = try XCTUnwrap(LinkAdoptionRefusal(error))
            XCTAssertEqual(refusal.rawValue, key)
            XCTAssertEqual(refusal.allowsRefresh, refresh)
        }
        XCTAssertNil(LinkAdoptionRefusal(URLError(.notConnectedToInternet)))
        for language in ["en", "ru"] {
            let path = try XCTUnwrap(Bundle.main.path(forResource: language, ofType: "lproj"))
            let bundle = try XCTUnwrap(Bundle(path: path))
            let messages = cases.map {
                bundle.localizedString(forKey: $0.1, value: nil, table: nil)
            }
            XCTAssertEqual(Set(messages).count, cases.count)
            for (message, entry) in zip(messages, cases) {
                XCTAssertFalse(message.isEmpty)
                XCTAssertNotEqual(message, entry.1)
            }
        }
    }

    func testDeviceLinkTransfersAndRevokesTheOwnerThroughTheLocalNode() throws {
        setTestNodeIdPowBits(bits: 8)
        setTestProfilePowBits(bits: 4)
        defer {
            setTestNodeIdPowBits(bits: 22)
            setTestProfilePowBits(bits: 11)
        }
        let owner = IdentitySlotStore(root: try identitySlotTestRoot())
        let receiver = IdentitySlotStore(root: try identitySlotTestRoot())
        let first = try owner.create()
        let source = try receiver.create()
        try activateLinkNetwork(in: owner, id: first.slot.id, peer: first.peerId)
        try activateLinkNetwork(in: receiver, id: source.slot.id, peer: source.peerId)
        try publishOwner(in: owner, id: first.slot.id, peer: first.peerId)
        let installed = try receiveLink(
            owner: owner, approvalSlot: (first.slot, first.peerId),
            receiver: receiver, source: (source.slot, source.peerId))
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
        try verifyRevocation(
            owner: owner, approval: (first.slot, first.peerId),
            receiver: receiver, installed: installed, target: source.peerId)
        XCTAssertEqual(try receiver.slots().map(\.id), [source.slot.id])
        XCTAssertEqual(try receiver.open(source.slot).peerId(), source.peerId)
        XCTAssertEqual(try owner.open(first.slot).peerId(), first.peerId)
    }

    private func receiveLink(
        owner: IdentitySlotStore, approvalSlot: (slot: IdentitySlot, peer: String),
        receiver: IdentitySlotStore, source: (slot: IdentitySlot, peer: String)
    ) throws -> IdentityLocation {
        let ownerID = IdentityLocation.slot(approvalSlot.slot.id).marker
        let sourceID = IdentityLocation.slot(source.slot.id).marker
        let cancelled = try MobileLinkReceiver.start(
            registry: receiver.registry, id: sourceID, expectedPeer: source.peer, wizard: false)
        XCTAssertEqual(cancelled.cancel(), .cancelled)
        XCTAssertEqual(try cancelled.poll(), .cancelled)
        XCTAssertNil(try cancelled.result())
        XCTAssertEqual(try receiver.slots().map(\.id), [source.slot.id])

        let invitation = try MobileLinkReceiver.start(
            registry: receiver.registry, id: sourceID, expectedPeer: source.peer, wizard: false)
        XCTAssertEqual(try invitation.poll(), .waiting)
        XCTAssertNil(try invitation.result())

        let qr = try invitation.qrMatrix()
        XCTAssertGreaterThan(qr.size, 0)
        XCTAssertEqual(qr.modules.count, Int(qr.size) * Int(qr.size))
        XCTAssertThrowsError(
            try MobileLinkApproval.prepare(
                registry: owner.registry, id: ownerID, expectedPeer: approvalSlot.peer,
                code: invitation.code() + "!"))
        XCTAssertNil(try invitation.result())

        let approval = try MobileLinkApproval.prepare(
            registry: owner.registry, id: ownerID, expectedPeer: approvalSlot.peer,
            code: invitation.code())
        XCTAssertEqual(approval.code(), invitation.code())
        try approval.confirmAndSend()
        XCTAssertEqual(try invitation.poll(), .completed)
        guard case let .installed(selection)? = try invitation.result() else {
            throw CoreError.Failed(message: "The receiver did not retain the installation receipt")
        }
        return try IdentityCandidate(native: selection.slot).location
    }

    private func verifyFavoriteSync(
        owner: IdentitySlotStore, approval: (slot: IdentitySlot, peer: String),
        receiver: IdentitySlotStore, installed: IdentityLocation, target: String
    ) throws {
        let ownerID = approval.slot.id
        let peer = approval.peer
        let ownerChats = try owner.registry.openChats(
            id: IdentityLocation.slot(ownerID).marker, expectedPeer: peer,
            store: PlatformKeyStore.forSlot(ownerID).requiringExistingKey())
        guard case let .slot(installedID) = installed else {
            return XCTFail("The received identity did not have its own slot")
        }
        let linkedChats = try receiver.registry.openChats(
            id: installed.marker, expectedPeer: peer,
            store: PlatformKeyStore.forSlot(installedID).requiringExistingKey())
        // Mail passes establish the own-device group. A favorite written before
        // the group exists is local, so drive setup until a probe arrives.
        let readiness = ProcessInfo.processInfo.systemUptime + 30
        while try !linkedChats.favoriteState(peerId: target) {
            guard ProcessInfo.processInfo.systemUptime < readiness else {
                throw CoreError.Failed(message: "Own-device favorite sync did not become ready")
            }
            _ = try ownerChats.receive()
            _ = try linkedChats.receive()
            try ownerChats.setFavorite(peerId: target, saving: true)
            _ = try ownerChats.receive()
            _ = try linkedChats.receive()
        }
        for saved in [false, true] {
            try ownerChats.setFavorite(peerId: target, saving: saved)
            let deadline = ProcessInfo.processInfo.systemUptime + 15
            while try linkedChats.favoriteState(peerId: target) != saved {
                guard ProcessInfo.processInfo.systemUptime < deadline else {
                    throw CoreError.Failed(message: "Favorite sync did not complete")
                }
                _ = try ownerChats.receive()
                _ = try linkedChats.receive()
            }
            XCTAssertEqual(
                try linkedChats.favoritePeers().contains(target), saved)
        }
    }

    private func verifyRevocation(
        owner: IdentitySlotStore, approval: (slot: IdentitySlot, peer: String),
        receiver: IdentitySlotStore, installed: IdentityLocation, target: String
    ) throws {
        let ownerID = approval.slot.id
        let peer = approval.peer
        let ownerKey = PlatformKeyStore.forSlot(ownerID)
        guard case let .slot(installedID) = installed else {
            return XCTFail("The received identity did not have its own slot")
        }
        let installedKey = PlatformKeyStore.forSlot(installedID)
        let credentials = installedKey.requiringExistingKey()
        _ = try receiver.registry.openChats(
            id: installed.marker, expectedPeer: peer, store: credentials)
        let recovery = MobileLinkRecovery(
            registry: receiver.registry, id: installed.marker,
            expectedPeer: peer, store: credentials)
        let review = try recovery.prepare()
        let choices = review.snapshot().differences.map {
            LinkReviewChoice(field: $0, source: .remote)
        }
        if !choices.isEmpty {
            _ = try review.confirm(choices: choices)
        }
        XCTAssertTrue(try recovery.prepare().resumeLink())
        try verifyFavoriteSync(
            owner: owner, approval: approval,
            receiver: receiver, installed: installed, target: target)
        let ownerDirectory = try MobileDeviceDirectory(
            registry: owner.registry, id: IdentityLocation.slot(ownerID).marker, expectedPeer: peer,
            store: ownerKey.requiringExistingKey())
        let linkedDirectory = try MobileDeviceDirectory(
            registry: receiver.registry, id: installed.marker,
            expectedPeer: peer, store: credentials)
        let linked = try linkedDirectory.snapshot(live: true)
        XCTAssertEqual(linked.state, .verified)
        XCTAssertEqual(linked.devices.count, 2)
        let currentDevice = linked.devices.first { $0.current }
        let linkedDevice = try XCTUnwrap(currentDevice)
        let before = try ownerDirectory.snapshot(live: true)
        XCTAssertEqual(before.state, .verified)
        XCTAssertEqual(before.devices.count, 2)
        XCTAssertTrue(before.devices.contains { $0.key == linkedDevice.key && !$0.current })
        XCTAssertNil(try linkedDirectory.revokedDevice())

        try ownerDirectory.revoke(deviceKey: linkedDevice.key)
        let after = try ownerDirectory.snapshot(live: true)
        XCTAssertEqual(after.state, .verified)
        XCTAssertEqual(after.devices.count, 1)
        XCTAssertTrue(try XCTUnwrap(after.devices.first).current)
        let removal = try XCTUnwrap(linkedDirectory.revokedDevice())
        _ = try removal.complete()
        XCTAssertFalse(try installedKey.containsWrappingKey())
        XCTAssertThrowsError(try receiver.open(installed))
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
        XCTAssertEqual(try store.slots().map(\.id), [created.slot.id])
    }

    private func publishOwner(in store: IdentitySlotStore, id: UUID, peer: String) throws {
        let location = IdentityLocation.slot(id)
        try store.withIdentity(location, peerId: peer) { dir, key in
            let draft = ProfileDraft(values: [
                "gender": 1, "birthYear": 1_990, "birthMonth": 1, "birthDay": 1,
            ])
            try saveProfileDraft(
                dir: dir, key: key, draft: ProfileRustDraftStore.record(from: draft))
        }
        let credentials = PlatformKeyStore.forSlot(id).requiringExistingKey()
        let publication: Data
        do {
            let session = try store.registry.openChats(
                id: location.marker, expectedPeer: peer, store: credentials)
            let review = try session.profilePublicationReview()
            publication = try session.confirmProfilePublication(review: review, attested: true)
        }
        let solver = try ProfileSolve.forSlot(
            registry: store.registry, id: location.marker, expectedPeer: peer)
        let deadline = ProcessInfo.processInfo.systemUptime + 15
        while try !solver.runSavedStep(id: publication).solved {
            guard ProcessInfo.processInfo.systemUptime < deadline else {
                throw CoreError.Failed(message: "Fixture profile proof did not complete")
            }
        }
        let session = try store.registry.openChats(
            id: location.marker, expectedPeer: peer, store: credentials)
        _ = try session.publishConfirmedProfile(id: publication)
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
