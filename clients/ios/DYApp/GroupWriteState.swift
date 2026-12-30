import Foundation

enum GroupWriteKind: Equatable {
    case create, join, invite, add, member
}

enum GroupWriteInput {
    case create(name: String, description: String, members: [String])
    case join(link: String)
    case invite(maxUses: UInt32?, approval: Bool)
    case add(peerId: String)
}

@MainActor
final class GroupWriteState: ObservableObject {
    @Published private(set) var kind: GroupWriteKind?
    @Published private(set) var opening = UUID()
    @Published private(set) var busy = false
    @Published private(set) var failed = false
    @Published private(set) var submitted = false
    @Published private(set) var inviteLink: String?

    private func current(_ expected: UUID) -> Bool { kind != nil && opening == expected }

    func show(_ next: GroupWriteKind) {
        guard !busy else { return }
        kind = next
        opening = UUID()
        busy = false
        failed = false
        submitted = false
        inviteLink = nil
    }

    func cancel(_ expected: UUID) {
        if current(expected), !busy { kind = nil }
    }

    func retire(_ expected: UUID) {
        guard current(expected) else { return }
        kind = nil
        busy = false
    }

    func admit(_ expected: UUID) -> Bool {
        guard current(expected), !busy, !submitted else { return false }
        busy = true
        failed = false
        return true
    }

    func complete(_ expected: UUID, result: Result<String?, Error>) {
        guard current(expected), busy else { return }
        busy = false
        switch result {
        case .success(let link):
            if link == nil, kind != .join {
                kind = nil
            } else {
                submitted = true
                inviteLink = link
            }

        case .failure:
            failed = true
        }
    }
}
