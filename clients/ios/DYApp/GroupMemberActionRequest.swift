import Foundation

enum GroupMemberOperation: Hashable {
    case remove, ban, makeAdmin, makeMember
}

struct GroupMemberActionRequest: Equatable {
    let groupId: Data
    let target: String
    let operation: GroupMemberOperation
}

func groupMemberOperations(
    _ member: GroupMemberView,
    own: GroupMemberView?
) -> [GroupMemberOperation] {
    guard let own, own.state == .member, own.role == .owner || own.role == .admin,
        member.state == .member, member.peerId != own.peerId, member.role != .owner
    else { return [] }
    var operations: [GroupMemberOperation] = [.remove]
    if own.role == .owner {
        operations.append(member.role == .admin ? .makeMember : .makeAdmin)
        operations.append(.ban)
    }
    return operations
}
