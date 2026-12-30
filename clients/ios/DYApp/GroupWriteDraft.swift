import SwiftUI

struct GroupWriteDraft {
    var first = ""
    var second = ""
    var members = ""
    var approval = true
    private(set) var validation: LocalizedStringKey?

    mutating func input(_ kind: GroupWriteKind) -> GroupWriteInput? {
        switch kind {
        case .create:
            return create()

        case .join:
            return join()

        case .invite:
            return invite()

        case .add:
            return add()

        case .member:
            return nil
        }
    }

    private mutating func create() -> GroupWriteInput? {
        let name = first.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !name.isEmpty else { return invalid("groups.nameRequired") }
        validation = nil
        let initial = members.split(whereSeparator: \.isWhitespace).map(String.init)
        return .create(
            name: name,
            description: second.trimmingCharacters(in: .whitespacesAndNewlines),
            members: initial
        )
    }

    private mutating func join() -> GroupWriteInput? {
        let link = first.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !link.isEmpty else { return invalid("groups.inviteRequired") }
        validation = nil
        return .join(link: link)
    }

    private mutating func add() -> GroupWriteInput? {
        let peerId = first.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !peerId.isEmpty else { return invalid("groups.peerRequired") }
        validation = nil
        return .add(peerId: peerId)
    }

    private mutating func invite() -> GroupWriteInput? {
        let uses = UInt32(first).flatMap { $0 > 0 ? $0 : nil }
        if !first.isEmpty, uses == nil { return invalid("groups.maxUsesInvalid") }
        validation = nil
        return .invite(maxUses: uses, approval: approval)
    }

    private mutating func invalid(_ key: LocalizedStringKey) -> GroupWriteInput? {
        validation = key
        return nil
    }
}
