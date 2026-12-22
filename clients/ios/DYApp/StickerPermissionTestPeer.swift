#if DEBUG && IOS_UI_FIXTURES && os(iOS)
    import Foundation

    enum StickerPermissionTestPeer {
        private struct Contact {
            let session: ChatSession
            let peer: String
            let database: StickerPermissionTestDatabase
        }

        private struct FixturePack {
            let id: Data
            var hex: String { id.map { String(format: "%02X", $0) }.joined() }
        }

        static var enabled: Bool {
            ProcessInfo.processInfo.arguments.contains("--ui-test-sticker-permission")
                && RustBridge.usesUITestSlot
        }

        static func start(owner: ChatIdentity) {
            Task.detached {
                do {
                    try verifyPermissions(owner)
                } catch {
                    NSLog("Sticker permission fixture stopped: %@", String(describing: error))
                }
            }
        }

        private static func verifyPermissions(_ owner: ChatIdentity) throws {
            let archive = ProcessInfo.processInfo.environment["DYAPP_UI_TEST_STICKER_PACK"]
            guard let archive, let bytes = Data(base64Encoded: archive) else {
                throw CocoaError(.fileReadCorruptFile)
            }
            let database = try RustBridge.withIdentity(owner.candidate, peerId: owner.peerId) {
                directory, _ in StickerPermissionTestDatabase(directory: directory)
            }
            let pack = try RustBridge.withChats(owner) {
                FixturePack(id: try $0.importStickerPack(archive: bytes).packId)
            }
            let kept = try contact()
            try verifyContact(kept, owner: owner, database: database, pack: pack, allowed: true)
            let forgotten = try contact()
            try verifyContact(
                forgotten, owner: owner, database: database, pack: pack, allowed: false)
            try require(
                database.hasPermission(kept.peer, pack: pack.hex),
                "Forgetting the second contact changed the first contact's permission")
            try send(
                "Confirmed request refused; first contact retained", to: owner.peerId,
                from: forgotten)
        }

        private static func contact() throws -> Contact {
            let directory = FileManager.default.temporaryDirectory.appendingPathComponent(
                "sticker-permission-\(UUID().uuidString)")
            let (session, peer, _) = try ChatTestPeer.published(directory: directory)
            return Contact(
                session: session, peer: peer,
                database: StickerPermissionTestDatabase(directory: directory.path))
        }

        private static func verifyContact(
            _ contact: Contact, owner: ChatIdentity, database: StickerPermissionTestDatabase,
            pack: FixturePack, allowed: Bool
        ) throws {
            let hex = pack.hex
            try send(ChatTestPeer.greeting, to: owner.peerId, from: contact)
            try awaitText(ChatTestPeer.reply, owner: owner.peerId, contact: contact)
            let sticker = try share(pack.id, owner: owner, contact: contact)
            try require(
                database.hasPermission(contact.peer, pack: hex),
                "The sticker did not grant permission")
            try send("Sticker permission ready", to: owner.peerId, from: contact)
            try awaitText("Request the sticker pack now", owner: owner.peerId, contact: contact)

            try require(
                database.hasPermission(contact.peer, pack: hex) == allowed,
                "The native confirmation left the incorrect contact permission")
            try require(
                !database.hasResponse(contact.peer, pack: hex), "A request was already answered")
            try require(
                contact.session.state(peerId: owner.peerId) == .open, "Requesting chat is not open")
            try require(
                RustBridge.withChats(owner) { try $0.state(peerId: contact.peer) } == .open,
                "Owner chat is not open")
            try request(sticker, owner: owner, contact: contact, ownerDatabase: database)
            try require(
                database.hasResponse(contact.peer, pack: hex) == allowed,
                "The exact request produced an incorrect response decision")
            if allowed {
                try ChatTestPeer.retrying("second client saves the authorized pack") {
                    try receive(owner: owner, contact: contact)
                    let status = try contact.session.chatStickerPackStatus(
                        peerId: owner.peerId, groupId: sticker.groupId, author: sticker.author,
                        id: sticker.id)
                    try require(
                        status.state == .saved, "The authorized pack has not yet been saved")
                }
                try send("Cancelled contact saved the pack", to: owner.peerId, from: contact)
            }
        }

        private static func share(_ pack: Data, owner: ChatIdentity, contact: Contact) throws
            -> ChatSticker
        {
            let sent = try RustBridge.withChats(owner) {
                try $0.submitSavedSticker(peerId: contact.peer, packId: pack, index: 0)
            }
            let id: Data
            switch sent {
            case let .accepted(messageID), let .queued(messageID, _):
                id = messageID
            }
            return try ChatTestPeer.retrying("contact receives the exact shared sticker") {
                try receive(owner: owner, contact: contact)
                let items = try contact.session.chatItems(peerId: owner.peerId)
                for case let .sticker(sticker) in items
                where sticker.id == id && sticker.author == owner.peerId && sticker.packId == pack {
                    return sticker
                }
                throw CocoaError(.fileReadNoSuchFile)
            }
        }

        private static func request(
            _ sticker: ChatSticker, owner: ChatIdentity, contact: Contact,
            ownerDatabase: StickerPermissionTestDatabase
        ) throws {
            let before = try contact.database.pendingWrites()
            let result = try contact.session.changeStickerPackRequest(
                peerId: owner.peerId, groupId: sticker.groupId, author: sticker.author,
                id: sticker.id,
                action: .request)
            guard case let .ready(status) = result, status.state == .waiting else {
                throw CocoaError(.fileReadCorruptFile)
            }
            let writes = try contact.database.pendingWrites().subtracting(before)
            try require(writes.count == 1, "The request must commit exactly one owner envelope")
            guard let write = writes.first else { throw CocoaError(.fileReadNoSuchFile) }
            try ChatTestPeer.retrying("native owner applies the exact late request") {
                try receive(owner: owner, contact: contact)
                try require(
                    ownerDatabase.authenticated(write), "The exact request has not been applied")
            }
        }

        private static func receive(owner: ChatIdentity, contact: Contact) throws {
            _ = try contact.session.receive()
            _ = try RustBridge.withChats(owner) { try $0.receive() }
        }

        private static func send(_ text: String, to owner: String, from contact: Contact) throws {
            try ChatTestPeer.retrying("commit fixture message") {
                _ = try contact.session.submitText(peerId: owner, text: text)
            }
        }

        private static func awaitText(_ text: String, owner: String, contact: Contact) throws {
            try ChatTestPeer.retrying("receive fixture transition message") {
                _ = try contact.session.receive()
                let messages = try contact.session.chatHistory(peerId: owner).messages
                try require(
                    messages.contains { $0.author == owner && $0.text == text },
                    "Waiting for \(text)")
            }
        }

        private static func require(_ condition: @autoclosure () throws -> Bool, _ message: String)
            throws
        {
            guard try condition() else {
                throw NSError(
                    domain: "StickerPermissionTestPeer", code: 1,
                    userInfo: [NSLocalizedDescriptionKey: message])
            }
        }
    }
#endif
