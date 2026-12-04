import Foundation

/// The identity whose chats a screen shows.
struct ChatIdentity: Sendable {
    let candidate: IdentityCandidate
    let peerId: String
}

final class PresenceAdmission: @unchecked Sendable {
    private let lock = NSLock()
    private var cancelled = false

    func cancel() {
        lock.withLock { cancelled = true }
    }

    func check() throws {
        if lock.withLock({ cancelled }) { throw CancellationError() }
    }
}

@MainActor
func announceForegroundPresence(_ identity: ChatIdentity) async {
    let admission = PresenceAdmission()
    await withTaskCancellationHandler {
        await ForegroundChatIO.perform {
            do {
                try admission.check()
                try RustBridge.withChats(identity) { session in
                    try admission.check()
                    _ = try session.announcePresence()
                }
            } catch {
                // Activity is best effort. A later foreground opening can try again.
            }
        }
    } onCancel: {
        admission.cancel()
    }
}

extension RustBridge {
    /// One session at a time: two would advance the same saved MLS state and the later one would
    /// drop the other's commit. Removing an identity waits too, so a receive cannot write into its folder.
    static let chatsLock = NSLock()

    /// Runs a blocking `action` on this identity's chats; call it off the main thread.
    static func withChats<T>(_ identity: ChatIdentity, _ action: (ChatSession) throws -> T) throws
        -> T
    {
        chatsLock.lock()
        defer { chatsLock.unlock() }
        let location = identity.candidate.location
        // Core bootstraps before admitting the shared lease; never wrap this call in another lease.
        let session = try identityStore().registry.openChats(
            id: location.marker, expectedPeer: identity.peerId,
            store: keyStore(for: location).requiringExistingKey())
        return try withExtendedLifetime(session) { try action(session) }
    }

    static func pendingPublication(for identity: ChatIdentity) throws -> Data? {
        try withChats(identity) { try $0.pendingPublicationId() }
    }

    static func cancelPendingPublication(for identity: ChatIdentity, id: Data) throws -> Bool {
        try withChats(identity) { try $0.cancelPendingPublication(id: id) }
    }

    /// The native probe must first establish authority for the original slot and device.
    static func completeRevokedDevice(_ identity: ChatIdentity) -> (removed: Bool, detail: String?)
    {
        do {
            let location = identity.candidate.location
            let directory = try MobileDeviceDirectory(
                registry: identityStore().registry, id: location.marker,
                expectedPeer: identity.peerId,
                store: keyStore(for: location).requiringExistingKey())
            guard let revoked = try directory.revokedDevice() else { return (false, nil) }
            return (true, try revoked.complete())
        } catch {
            return (false, nil)
        }
    }

    /// How `searcher` names `peers`; waits like a session, as it opens the same folder's database.
    static func contactNames(
        searcher: ProfileSearcher, peers: [String]
    ) throws -> [ContactNameView] {
        chatsLock.lock()
        defer { chatsLock.unlock() }
        return try searcher.contactNamesSlot(peerIds: peers)
    }

    /// Whether full peer photos load without a tap now; waits like a session for the same reason.
    static func peerPhotosLoadByThemselves(_ identity: ChatIdentity) throws -> Bool {
        chatsLock.lock()
        defer { chatsLock.unlock() }
        return try withIdentity(identity.candidate, peerId: identity.peerId) { dir, key in
            try peerPhotoAuto(dir: dir, key: key)
        }
    }
}
