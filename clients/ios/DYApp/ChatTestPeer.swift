#if DEBUG
    import Foundation

    #if IOS_UI_FIXTURES
        private final class MailStageLog: MobileMailDiagnostics {
            func record(line: String) { NSLog("DYAPP_MAIL_STAGE %@", line) }
        }
    #endif

    /// A second identity on the local node for the two-peer UI tests. XCUITest runs out of process and
    /// cannot reach the FFI, so the app under test hosts the peer behind a launch argument.
    enum ChatTestPeer {
        typealias Published = (session: ChatSession, peer: String, mailbox: String)

        static let stickerResume = DispatchSemaphore(value: 0)
        static let newDeviceTrigger = DispatchSemaphore(value: 0)
        private static let presenceChatOpened = DispatchSemaphore(value: 0)
        static var pausesStickerResponse: Bool {
            ProcessInfo.processInfo.arguments.contains("--ui-test-pause-sticker-response")
        }

        static let greeting = "Hello from the peer"
        static let reply = "Hello back"
        static let confirmation = "Got your reply"
        static let sharedProfileReceived = "Shared profile received"

        static var enabled: Bool {
            #if IOS_UI_FIXTURES && os(iOS)
                if StickerPermissionTestPeer.enabled { return true }
            #endif
            return ProcessInfo.processInfo.arguments.contains("--ui-test-chat-peer") || likesFirst
                || groupsFirst || viewsFirst
                || sharesProfile || forwardsToPeer || searchResults
        }

        private static var forwardsToPeer: Bool {
            ProcessInfo.processInfo.arguments.contains("--ui-test-chat-forward")
        }
        private static var likesFirst: Bool {
            ProcessInfo.processInfo.arguments.contains("--ui-test-chat-peer-likes")
        }
        private static var searchResults: Bool {
            ProcessInfo.processInfo.arguments.contains("--ui-test-search-peers")
        }

        private static var exchangesPresence: Bool {
            ProcessInfo.processInfo.arguments.contains("--ui-test-peer-presence")
        }

        private static var viewsFirst: Bool {
            ProcessInfo.processInfo.arguments.contains("--ui-test-chat-peer-views")
        }
        private static var groupsFirst: Bool {
            ProcessInfo.processInfo.arguments.contains("--ui-test-group-peer")
        }

        private static var sharesProfile: Bool {
            ProcessInfo.processInfo.arguments.contains("--ui-test-chat-peer-shares")
        }
        private static var addsDevice: Bool {
            ProcessInfo.processInfo.arguments.contains("--ui-test-peer-new-device")
        }

        static func chatOpenedForPresence() {
            if exchangesPresence { presenceChatOpened.signal() }
        }

        #if IOS_UI_FIXTURES
            static func traceViewReceive(_ outcome: Result<UInt32, Error>, previous: inout Bool?) {
                guard viewsFirst else { return }
                switch outcome {
                case let .success(count):
                    if previous != true || count > 0 {
                        NSLog("ChatTestPeer receiver mailbox completed: %u changes", count)
                    }
                    previous = true

                case .failure:
                    if previous != false { NSLog("ChatTestPeer receiver mailbox failed") }
                    previous = false
                }
            }
        #endif

        /// Sends the first message once `me` has published, waits for the reply and confirms it. With
        /// the likes argument it likes `me` and stops instead; with the shares argument its confirmation
        /// is an ordinary link naming the app owner, followed by an acknowledgement after receipt.
        static func start(identity: ChatIdentity) {
            #if IOS_UI_FIXTURES && os(iOS)
                if StickerPermissionTestPeer.enabled {
                    StickerPermissionTestPeer.start(owner: identity)
                    return
                }
            #endif
            let me = identity.peerId
            if searchResults {
                startSearchResults(me: me)
                return
            }
            #if IOS_UI_FIXTURES
                enableMailDiagnostics(sink: MailStageLog())
            #endif
            Task.detached {
                do {
                    let (session, sender, _) = try published()
                    try await runFixture(identity: identity, session: session, sender: sender)
                    if addsDevice {
                        try await addDevice(session: session)
                    }
                } catch {
                    NSLog("ChatTestPeer stopped: %@", String(describing: error))
                }
            }
        }

        private static func runFixture(
            identity: ChatIdentity, session: ChatSession, sender: String
        ) async throws {
            let me = identity.peerId
            if groupsFirst {
                try startGroup(identity: identity, session: session, member: sender)
            } else if viewsFirst {
                NSLog("ChatTestPeer incoming view fixture started")
                try sendView(to: me, session: session)
            } else if likesFirst {
                try retrying("like") { _ = try session.like(peerId: me, liked: true) }
                if exchangesPresence {
                    let opened = await IdentityIO.performBlocking {
                        presenceChatOpened.wait(timeout: .now() + 300) == .success
                    }
                    guard opened else { throw URLError(.timedOut) }
                    try exchangePresence(with: me, session: session)
                }
            } else {
                let answer = try replyContent(to: me)
                try converse(with: me, session: session, answer: answer)
                if let archive = ProcessInfo.processInfo.environment[
                    "DYAPP_UI_TEST_STICKER_PACK"]
                {
                    try await exchangeSticker(
                        with: me, sender: sender, session: session, archive: archive)
                }
                if forwardsToPeer {
                    startForwardDestination(me: me)
                    try sendForwardSourcePhoto(to: me, session: session)
                }
            }
        }

        private static func startGroup(
            identity: ChatIdentity, session: ChatSession, member: String
        ) throws {
            let groupId = try RustBridge.withChats(identity) { owner in
                try owner.createGroupAndSubmit(
                    name: "Native team",
                    description: "Group description",
                    members: [member]
                )
            }
            try retrying("the UI-test group Welcome") {
                _ = try session.receive()
                guard try session.group(groupId: groupId) != nil else {
                    throw CocoaError(.fileReadNoSuchFile)
                }
            }
        }

        private static func startSearchResults(me: String) {
            Task.detached {
                do {
                    let photo = try published(withPhoto: true)
                    let empty = try published()
                    let sessions = [photo.session, empty.session]
                    try retrying("search fixture greeting") {
                        _ = try empty.session.submitText(peerId: me, text: greeting)
                    }
                    try retrying("search fixture like") {
                        _ = try photo.session.like(peerId: me, liked: true)
                    }
                    // Both real peers must keep serving media for the rest of this UI-test process.
                    await withCheckedContinuation { (_: CheckedContinuation<Void, Never>) in
                        _ = sessions
                    }
                } catch {
                    NSLog("ChatTestPeer stopped: %@", String(describing: error))
                }
            }
        }

        private static func exchangeSticker(
            with peer: String, sender: String, session: ChatSession, archive: String
        ) async throws {
            guard let bytes = Data(base64Encoded: archive) else {
                throw CocoaError(.fileReadCorruptFile)
            }
            let pack = try session.importStickerPack(archive: bytes)
            var submission: ChatSubmission?
            try retrying("sticker commitment") {
                submission = try session.submitSavedSticker(
                    peerId: peer, packId: pack.packId, index: 0)
            }
            if case .queued? = submission {
                try retrying("sticker outbox before pause") { _ = try session.receive() }
            }
            if pausesStickerResponse {
                try await expireStickerMedia(sender: sender)
                try retrying("expired sticker signal") {
                    _ = try session.submitText(peerId: peer, text: "Sticker media expired")
                }
            }
            if pausesStickerResponse, await waitForStickerResume() == false {
                throw CocoaError(.fileReadNoSuchFile)
            }
            try retrying("returned sticker receipt") {
                _ = try session.receive()
                let returned = try session.chatItems(peerId: peer).contains {
                    guard case let .sticker(sticker) = $0 else { return false }
                    return sticker.author == peer && sticker.packId == pack.packId
                }
                guard returned else { throw CocoaError(.fileReadNoSuchFile) }
            }
            try retrying("returned sticker acknowledgement") {
                _ = try session.submitText(peerId: peer, text: "Sticker received by peer")
            }
        }
    }

    extension ChatTestPeer {
        private static func addDevice(session: ChatSession) async throws {
            let confirmed = await IdentityIO.performBlocking {
                newDeviceTrigger.wait(timeout: .now() + 150) == .success
            }
            guard confirmed else { throw URLError(.timedOut) }
            let device = try IdentityKey.generate()
            try retrying("new device publication") {
                _ = try session.publishAddedDeviceForUi(newDevice: device)
            }
        }

        private static func exchangePresence(with peer: String, session: ChatSession) throws {
            try retrying("matched peer presence") {
                _ = try session.receive()
                try session.setPresenceEnabled(enabled: false)
                guard try !session.announcePresence() else {
                    throw CocoaError(.fileWriteUnknown)
                }
                try session.setPresenceEnabled(enabled: true)
                guard try session.announcePresence() else {
                    throw CocoaError(.fileReadNoSuchFile)
                }
            }
            try retrying("foreground presence acknowledgement") {
                _ = try session.receive()
                guard try session.activeChatPeers().contains(peer) else {
                    throw CocoaError(.fileReadNoSuchFile)
                }
                _ = try session.submitText(peerId: peer, text: "Foreground presence received")
            }
        }

        private static func waitForStickerResume() async -> Bool {
            await withCheckedContinuation { continuation in
                DispatchQueue.global(qos: .userInitiated).async {
                    let resumed = stickerResume.wait(timeout: .now() + 150) == .success
                    continuation.resume(returning: resumed)
                }
            }
        }

        private static func expireStickerMedia(sender: String) async throws {
            guard let endpoint = URL(string: "http://127.0.0.1:33448/\(sender)") else {
                throw CocoaError(.fileReadInvalidFileName)
            }
            var request = URLRequest(url: endpoint, timeoutInterval: 30)
            request.httpMethod = "POST"
            let (_, response) = try await URLSession.shared.data(for: request)
            guard (response as? HTTPURLResponse)?.statusCode == 204 else {
                throw CocoaError(.fileReadUnknown)
            }
        }

        private static func sendForwardSourcePhoto(to peer: String, session: ChatSession) throws {
            let photo = try PhotoPrep.prepare(
                PhotoPrep.samplePNG(width: 640, height: 480, red: 0.5, alpha: 1))
            try retrying("forward source photo commitment") {
                _ = try session.submitChatPhoto(
                    peerId: peer, photo: photo.full, preview: photo.thumbnail,
                    width: photo.width, height: photo.height)
            }
        }

        private static func startForwardDestination(me: String) {
            Thread.detachNewThread {
                do {
                    let (session, _, _) = try published()
                    try retrying("forward destination greeting") {
                        _ = try session.submitText(peerId: me, text: "Forward destination")
                    }
                    try retrying("forward destination receipt") {
                        _ = try session.receive()
                        let messages = try session.chatHistory(peerId: me).messages
                        guard
                            messages.contains(where: {
                                $0.author == me && $0.forwarded && $0.text == greeting
                                    && !$0.deleted
                            })
                        else {
                            throw CocoaError(.fileReadNoSuchFile)
                        }
                    }
                    try retrying("forward destination acknowledgement") {
                        _ = try session.submitText(peerId: me, text: "Forwarded text received")
                    }
                    try retrying("forward destination photo receipt") {
                        _ = try session.receive()
                        let photos = try session.chatPhotos(peerId: me)
                        guard photos.contains(where: { $0.author == me && $0.forwarded }) else {
                            throw CocoaError(.fileReadNoSuchFile)
                        }
                    }
                    try acknowledgeForwardedPhoto(to: me, session: session)
                } catch {
                    NSLog("ChatTestPeer forward destination stopped: %@", String(describing: error))
                }
            }
        }

        private static func acknowledgeForwardedPhoto(to peer: String, session: ChatSession) throws
        {
            let submission = try retrying("forward destination photo acknowledgement") {
                try session.submitText(peerId: peer, text: "Forwarded photo received")
            }
            guard case let .queued(id, _) = submission else { return }
            // The final send has no later receive stage to drive its committed outbox entry.
            try retrying("forward destination photo acknowledgement delivery") {
                _ = try session.receive()
                let messages = try session.chatHistory(peerId: peer).messages
                guard
                    messages.contains(where: {
                        $0.id == id
                            && ($0.delivery == .nodeAccepted || $0.delivery == .deviceReceived)
                    })
                else {
                    throw CocoaError(.fileWriteUnknown)
                }
            }
        }

        private static func sendView(to peer: String, session: ChatSession) throws {
            try session.setProfileViewsEnabled(enabled: true)
            try retrying("view recipient publication") {
                guard try !session.profiles(peerIds: [peer]).isEmpty else {
                    throw CocoaError(.fileReadNoSuchFile)
                }
            }
            var submitted: ChatSubmission?
            // Only a thrown precommit failure can start a fresh opening.
            try retrying("view commitment") {
                let opening = try session.profileViewOpening(peerId: peer)
                submitted = try session.submitProfileView(opening: opening)
            }
            guard let submission = submitted else {
                throw CocoaError(.fileWriteUnknown)
            }
            if case .queued = submission {
                NSLog("ChatTestPeer incoming view queued")
                try retrying("view outbox") { _ = try session.receive() }
                NSLog("ChatTestPeer incoming view queue receive completed")
            } else {
                NSLog("ChatTestPeer incoming view accepted by node")
            }
        }

        private static func replyContent(to peer: String) throws -> String {
            guard sharesProfile else { return confirmation }
            guard let link = profileLinkText(peerId: peer) else {
                throw CocoaError(.fileReadCorruptFile)
            }
            return link
        }

        #if IOS_UI_FIXTURES
            static func prepareOwner(_ candidate: IdentityCandidate, peer: String) throws {
                let draft = ProfileDraft(values: ["birthMonth": 5])
                try RustBridge.storeProfileDraft(for: candidate, peerId: peer, draft: draft)
                let checker = try ConnectionCheck.forSlot(
                    registry: RustBridge.identityStore().registry,
                    id: candidate.location.marker, expectedPeer: peer)
                try activateLocalNode(checker)
                let owner = ChatIdentity(candidate: candidate, peerId: peer)
                let id = try RustBridge.confirmProfilePublication(
                    for: owner, expected: draft, attested: true)
                try RustBridge.withIdentity(candidate, peerId: peer) { dir, key in
                    let solver = try ProfileSolve(dir: dir, key: key)
                    try retrying("owner profile proof") {
                        guard try solver.runSavedStep(id: id).solved else {
                            throw CocoaError(.fileReadNoSuchFile)
                        }
                    }
                }
                let published = try RustBridge.publishProfile(for: owner, id: id)
                guard !published.pending else { throw CocoaError(.fileWriteUnknown) }
            }
        #endif

        private static func activateLocalNode(_ checker: ConnectionCheck) throws {
            try retrying("network activation") {
                _ = try checker.run(
                    draft: NetworkSettings(seeds: ["127.0.0.1:33445"], name: ""), waitMs: 15_000)
                _ = try checker.activate()
            }
        }

        static func published(directory: URL? = nil, withPhoto: Bool = false) throws -> Published {
            let dir =
                directory
                ?? FileManager.default.temporaryDirectory.appendingPathComponent(
                    "peer-\(UUID().uuidString)")
            try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
            let key = try IdentityKey.generate()
            var draft = ProfileDraft(values: [
                "gender": 1, "birthYear": 1_990, "birthMonth": 1, "birthDay": 1,
            ])
            if likesFirst || withPhoto { draft.name = "Chat test peer" }
            try saveProfileDraft(
                dir: dir.path, key: key, draft: ProfileRustDraftStore.record(from: draft))
            let checker = try ConnectionCheck(dir: dir.path)
            try activateLocalNode(checker)
            let solver = try ProfileSolve(dir: dir.path, key: key)
            try retrying("peer profile proof") {
                guard try solver.runStep(attested: true).solved else {
                    throw CocoaError(.fileReadNoSuchFile)
                }
            }
            if likesFirst || withPhoto {
                let photo = try PhotoPrep.prepare(
                    PhotoPrep.samplePNG(width: 640, height: 480, red: 0.5, alpha: 1))
                _ = try addProfilePhoto(
                    dir: dir.path, key: key, full: photo.full, thumbnail: photo.thumbnail)
            }
            // shortcut: the peer's Keychain wrapping key stays behind after a run;
            // clean it if this fixture ever leaves disposable CI.
            let store = PlatformKeyStore.forSlot(UUID())
            let device = try IdentityKey.generate()
            let session = try ChatSession.open(
                dir: dir.path, key: key, deviceKey: device, store: store,
                wrappedStateKey: newChatStateKey(store: store)
            )
            try retrying("profile publication") { _ = try session.publishProfile(attested: true) }
            return (session, key.peerId(), device.peerId())
        }

        private static func converse(with me: String, session: ChatSession, answer: String) throws {
            // Accepted and Queued both committed; retry only a precommit failure.
            try retrying("greeting commitment") {
                _ = try session.submitText(peerId: me, text: greeting)
            }
            try retrying("owner reply") {
                _ = try session.receive()
                let messages = try session.chatHistory(peerId: me).messages
                guard messages.contains(where: { $0.author == me && $0.text == reply }) else {
                    throw CocoaError(.fileReadNoSuchFile)
                }
            }
            if forwardsToPeer { return }
            try retrying("answer commitment") {
                _ = try session.submitText(peerId: me, text: answer)
            }
            if sharesProfile {
                try retrying("shared owner profile receipt") {
                    _ = try session.receive()
                    let received = try session.chatHistory(peerId: me).messages.filter {
                        $0.author == me && $0.text == answer && !$0.deleted
                    }
                    guard received.count == 1 else { throw CocoaError(.fileReadNoSuchFile) }
                }
                try retrying("profile receipt acknowledgement") {
                    _ = try session.submitText(peerId: me, text: sharedProfileReceived)
                }
            }
        }

        /// Native IO completion drives the next check; every protocol transition gets a new deadline.
        static func retrying<Value>(_ stage: String, _ action: () throws -> Value) throws
            -> Value
        {
            let deadline = ProcessInfo.processInfo.systemUptime + 150
            var failure: Error = CocoaError(.fileReadNoSuchFile)
            repeat {
                do {
                    return try action()
                } catch {
                    failure = error
                }
            } while ProcessInfo.processInfo.systemUptime < deadline
            NSLog("ChatTestPeer deadline for %@: %@", stage, String(describing: failure))
            throw failure
        }
    }
#endif
