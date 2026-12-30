import Foundation

extension ChatFeed {
    func execute(
        _ input: GroupWriteInput, groupId: Data?, in context: Context
    ) async -> Result<String?, Error> {
        let result: Result<String?, Error> = await call(context) { session in
            switch input {
            case let .create(name, description, members):
                _ = try session.createGroupAndSubmit(
                    name: name, description: description, members: members)
                return nil

            case let .join(link):
                _ = try session.joinGroupInvite(link: link)
                return nil

            case let .add(peerId):
                guard let groupId else { throw CoreError.Failed(message: "groupId") }
                try session.addGroupMemberAndSubmit(groupId: groupId, peerId: peerId)
                return nil

            case let .invite(maxUses, approval):
                guard let groupId else { throw CoreError.Failed(message: "groupId") }
                return try session.createGroupInvite(
                    groupId: groupId,
                    expiresAtMs: nil,
                    maxUses: maxUses,
                    approval: approval
                ).encode()
            }
        }
        if isCurrent(context) { await read() }
        return result
    }

    func groupMembers(
        _ group: GroupView, in context: Context
    ) async -> Result<[GroupMemberView], Error> {
        await call(context) { try $0.groupMembers(groupId: group.groupId) }
    }

    func changeGroupMember(
        _ request: GroupMemberActionRequest, in context: Context
    ) async -> Result<Void, Error> {
        let result = await call(context) { session in
            switch request.operation {
            case .remove:
                try session.removeGroupMemberAndSubmit(
                    groupId: request.groupId, target: request.target)

            case .ban:
                try session.banGroupMemberAndSubmit(
                    groupId: request.groupId, target: request.target)

            case .makeAdmin:
                try session.setGroupMemberRoleAndSubmit(
                    groupId: request.groupId, target: request.target, role: .admin)

            case .makeMember:
                try session.setGroupMemberRoleAndSubmit(
                    groupId: request.groupId, target: request.target, role: .member)
            }
        }
        if isCurrent(context) { await read() }
        return result
    }

    func canManageGroup(_ group: GroupView, in context: Context) async -> Result<Bool, Error> {
        await call(context) { session in
            try session.groupMembers(groupId: group.groupId).contains {
                $0.peerId == context.identity.peerId && $0.state == .member
                    && ($0.role == .owner || $0.role == .admin)
            }
        }
    }

    func pendingGroupJoinRequests(
        _ group: GroupView, in context: Context
    ) async -> Result<[GroupJoinRequest], Error> {
        await call(context) { session in
            try session.pendingGroupJoinRequests().filter { $0.groupId() == group.groupId }
        }
    }

    func approveGroupJoinRequest(
        _ request: GroupJoinRequest, in context: Context
    ) async -> Result<Void, Error> {
        let result = await call(context) {
            try $0.approveGroupJoinRequestAndSubmit(request: request)
        }
        if isCurrent(context) { await read() }
        return result
    }
}
