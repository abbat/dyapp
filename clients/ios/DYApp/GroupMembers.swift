import SwiftUI

struct GroupMembers: View {
    let group: GroupView
    let result: Result<[GroupMemberView], Error>?
    let ownPeer: String
    @ObservedObject var feed: ChatFeed
    @ObservedObject var invites: GroupWriteState
    @StateObject private var actions = GroupWriteState()
    @State private var request: GroupMemberActionRequest?

    var body: some View {
        Button("groups.addMember") { invites.show(.add) }
            .disabled(invites.busy)
            .accessibilityIdentifier("group-add")
        GroupMemberRows(
            group: group,
            result: result,
            ownPeer: ownPeer,
            actions: actions
        ) { request = $0 }
        GroupMemberActionPresenter(actions: actions, request: request, feed: feed)
    }
}

private struct GroupMemberRows: View {
    let group: GroupView
    let result: Result<[GroupMemberView], Error>?
    let ownPeer: String
    @ObservedObject var actions: GroupWriteState
    let select: (GroupMemberActionRequest) -> Void

    var body: some View {
        if case .failure = result {
            Text("groups.actionFailed").font(.caption)
                .accessibilityIdentifier("group-members-failed")
        }
        if case .success(let members) = result, !members.isEmpty {
            let own = members.first { $0.peerId == ownPeer }
            Text("groups.members").font(.headline)
            LazyVStack(alignment: .leading) {
                ForEach(members, id: \.peerId) { member in
                    GroupMemberRow(
                        groupId: group.groupId,
                        member: member,
                        own: own,
                        actions: actions,
                        select: select
                    )
                }
            }
            .accessibilityIdentifier("group-members")
        }
    }
}

struct GroupMemberRow: View {
    let groupId: Data
    let member: GroupMemberView
    let own: GroupMemberView?
    @ObservedObject var actions: GroupWriteState
    let select: (GroupMemberActionRequest) -> Void

    var body: some View {
        VStack(alignment: .leading) {
            Text(
                member.displayName.flatMap { $0.isEmpty ? nil : $0 }
                    ?? groupPeerLabel(member.peerId)
            )
            Text(
                verbatim: "\(NSLocalizedString(memberRole(member.role), comment: "")) / "
                    + "\(NSLocalizedString(memberState(member.state), comment: ""))"
            )
            .font(.caption)
            ForEach(groupMemberOperations(member, own: own), id: \.self) { operation in
                Button {
                    select(
                        GroupMemberActionRequest(
                            groupId: groupId,
                            target: member.peerId,
                            operation: operation
                        )
                    )
                    actions.show(.member)
                } label: {
                    Text(
                        String(
                            format: NSLocalizedString(memberOperationLabel(operation), comment: ""),
                            groupPeerLabel(member.peerId)
                        )
                    )
                }
                .disabled(actions.busy)
                .accessibilityIdentifier(
                    "group-\(memberOperationTag(operation))-\(groupPeerLabel(member.peerId))"
                )
            }
        }
        .accessibilityIdentifier("group-member-\(groupPeerLabel(member.peerId))")
    }
}

private struct GroupMemberActionPresenter: View {
    @ObservedObject var actions: GroupWriteState
    let request: GroupMemberActionRequest?
    @ObservedObject var feed: ChatFeed

    var body: some View {
        if let request, actions.kind != nil, !actions.submitted {
            let expected = actions.opening
            ScrollView {
                VStack(alignment: .leading, spacing: DesignSpacing.regular) {
                    Text(
                        String(
                            format: NSLocalizedString(
                                memberOperationLabel(request.operation),
                                comment: ""
                            ),
                            groupPeerLabel(request.target)
                        )
                    )
                    .font(.headline)
                    if let prompt = memberOperationPrompt(request.operation) {
                        Text(prompt).font(.caption)
                    }
                    Text(request.target).accessibilityIdentifier("group-member-target")
                    if actions.failed {
                        Text("groups.actionFailed").font(.caption)
                            .accessibilityIdentifier("group-member-failed")
                    }
                    if actions.busy { Text("view.sending").font(.caption) }
                    HStack {
                        Spacer()
                        Button("search.cancel") { actions.cancel(expected) }
                            .disabled(actions.busy)
                            .accessibilityIdentifier("group-member-cancel")
                        Button(
                            String(
                                format: NSLocalizedString(
                                    memberOperationLabel(request.operation),
                                    comment: ""
                                ),
                                groupPeerLabel(request.target)
                            ),
                            action: confirm
                        )
                        .disabled(actions.busy)
                        .accessibilityIdentifier("group-member-confirm")
                    }
                }
                .padding()
            }
            .id(expected)
            .onDisappear { actions.retire(expected) }
        }
    }

    private func confirm() {
        guard let request, let context = feed.context,
            actions.admit(actions.opening)
        else { return }
        let expected = actions.opening
        Task {
            let result = await feed.changeGroupMember(request, in: context)
            actions.complete(expected, result: result.map { _ in nil })
        }
    }
}

func memberOperationLabel(_ operation: GroupMemberOperation) -> String {
    switch operation {
    case .remove:
        "groups.removeFor"

    case .ban:
        "groups.banFor"

    case .makeAdmin:
        "groups.makeAdminFor"

    case .makeMember:
        "groups.makeMemberFor"
    }
}

private func memberOperationPrompt(_ operation: GroupMemberOperation) -> LocalizedStringKey? {
    switch operation {
    case .remove:
        "groups.removePrompt"

    case .ban:
        "groups.banPrompt"

    case .makeAdmin, .makeMember:
        nil
    }
}

private func memberOperationTag(_ operation: GroupMemberOperation) -> String {
    switch operation {
    case .remove:
        "remove"

    case .ban:
        "ban"

    case .makeAdmin, .makeMember:
        "role"
    }
}

func memberRole(_ role: GroupRole) -> String {
    switch role {
    case .owner:
        "groups.role.owner"

    case .admin:
        "groups.role.admin"

    case .member:
        "groups.role.member"
    }
}

func memberState(_ state: GroupState) -> String {
    switch state {
    case .invited:
        "groups.state.invited"

    case .member:
        "groups.state.member"

    case .left:
        "groups.state.left"

    case .removed:
        "groups.state.removed"

    case .awaitingApproval:
        "groups.state.awaitingApproval"

    case .banned:
        "groups.state.banned"
    }
}
