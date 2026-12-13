#if IOS_UI_FIXTURES
    import Foundation

    /// Runs the other phone through the real registry and local node before the UI polls the result.
    func autoApproveLinkForUI(_ code: String) -> Bool {
        do {
            let root = FileManager.default.temporaryDirectory.appendingPathComponent(
                "dyapp-link-ui-\(UUID().uuidString)", isDirectory: true)
            try FileManager.default.createDirectory(at: root, withIntermediateDirectories: true)
            let owner = IdentitySlotStore(root: root)
            let created = try owner.create()
            try activateLinkNetwork(in: owner, id: created.slot.id, peer: created.peerId)
            try publishLinkOwner(in: owner, id: created.slot.id, peer: created.peerId)
            let approval = try MobileLinkApproval.prepare(
                registry: owner.registry, id: IdentityLocation.slot(created.slot.id).marker,
                expectedPeer: created.peerId, code: code)
            try approval.confirmAndSend()
            return true
        } catch {
            NSLog("UI link owner fixture failed: \(String(describing: error))")
            return false
        }
    }

    private func activateLinkNetwork(
        in store: IdentitySlotStore, id: UUID, peer: String
    ) throws {
        let check = try ConnectionCheck.forSlot(
            registry: store.registry, id: id.uuidString.lowercased(), expectedPeer: peer)
        _ = try check.run(
            draft: NetworkSettings(seeds: ["127.0.0.1:33445"], name: ""), waitMs: 5_000)
        _ = try check.activate()
    }

    func seedLinkedDraftForUI(_ update: IdentityUpdate) throws {
        guard ProcessInfo.processInfo.arguments.contains("--ui-test-link-divergent-draft"),
            case let .ready(candidate, peerId) = update.resolution
        else { return }
        let recovery = try RustBridge.linkRecovery(for: candidate.location, peerId: peerId)
        try recovery.stageIosReviewRetry()
        let store = try RustBridge.identityStore()
        try store.withIdentity(candidate.location, peerId: peerId) { dir, key in
            try saveProfileDraft(
                dir: dir, key: key, draft: linkedProfileDraft(name: "Local draft"))
        }
    }

    private func linkedProfileDraft(name: String) throws -> PublicProfileDraft {
        try ProfileRustDraftStore.record(
            from: ProfileDraft(
                values: ["gender": 1, "birthYear": 1_990, "birthMonth": 1, "birthDay": 1],
                name: name))
    }

    private func publishLinkOwner(in store: IdentitySlotStore, id: UUID, peer: String) throws {
        let location = IdentityLocation.slot(id)
        try store.withIdentity(location, peerId: peer) { dir, key in
            try saveProfileDraft(
                dir: dir, key: key, draft: linkedProfileDraft(name: "Published owner"))
        }
        let credentials = PlatformKeyStore.forSlot(id).requiringExistingKey()
        let publication: Data
        // Release the exclusive chat lease before opening the publisher again.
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
        let reopened = try store.registry.openChats(
            id: location.marker, expectedPeer: peer, store: credentials)
        _ = try reopened.publishConfirmedProfile(id: publication)
    }
#endif
