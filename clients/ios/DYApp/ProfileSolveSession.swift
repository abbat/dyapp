import Foundation

struct ProfileWorkProgress: Sendable {
    let solved: Bool
    let cancelled: Bool
    let nextNonce: UInt64
}

enum ProfileWorkAttempt: Sendable {
    case progress(ProfileWorkProgress)
    case failed
}

/// UniFFI's Rust object synchronizes each step and accepts cancellation on another thread.
final class ProfileSolveSession: @unchecked Sendable {
    private let solver: ProfileSolve

    init(solver: ProfileSolve) {
        self.solver = solver
    }

    static func completeSavedProof(id: Data, for identity: ChatIdentity) async -> Bool {
        let session = await IdentityIO.performBlocking {
            try? RustBridge.profileSolveSession(for: identity.candidate, peerId: identity.peerId)
        }
        guard let session else { return false }
        while !Task.isCancelled {
            guard case .progress(let progress) = await session.runSavedStep(id: id),
                !progress.cancelled
            else { return false }
            if progress.solved { return !Task.isCancelled }
        }
        return false
    }

    func runSavedStep(id: Data) async -> ProfileWorkAttempt {
        await IdentityIO.performBlocking { [self] () -> ProfileWorkAttempt in
            do {
                let step = try solver.runSavedStep(id: id)
                return .progress(
                    ProfileWorkProgress(
                        solved: step.solved, cancelled: step.cancelled,
                        nextNonce: step.nextNonce))
            } catch {
                return .failed
            }
        }
    }

    func cancel() {
        solver.cancel()
    }
}
