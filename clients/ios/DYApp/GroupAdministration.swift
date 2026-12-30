import SwiftUI

struct GroupAdministration: View {
    let group: GroupView
    @ObservedObject var feed: ChatFeed
    @StateObject private var invites = GroupWriteState()
    @State private var managing: Result<Bool, Error>?
    @State private var pending: Result<[GroupJoinRequest], Error>?
    @State private var members: Result<[GroupMemberView], Error>?
    @State private var approving = false
    @State private var approvalFailed = false

    var body: some View {
        if case .success(true) = managing {
            Button("groups.createInvite") { invites.show(.invite) }
                .disabled(invites.busy)
                .accessibilityIdentifier("group-invite")
            GroupMembers(
                group: group,
                result: members,
                ownPeer: feed.me ?? "",
                feed: feed,
                invites: invites
            )
            GroupApprovalRows(
                pending: pending,
                approving: approving,
                failed: approvalFailed,
                approve: approve
            )
        }
        GroupWriteSheetPresenter(invites: invites, feed: feed, group: group)
            .task(
                id: GroupReadID(
                    owner: feed.owner,
                    groupId: group.groupId,
                    version: feed.version
                )
            ) { await read() }
    }

    private func read() async {
        managing = nil
        pending = nil
        members = nil
        guard let context = feed.context else { return }
        let allowed = await feed.canManageGroup(group, in: context)
        guard !Task.isCancelled, feed.isCurrent(context) else { return }
        managing = allowed
        guard case .success(true) = allowed else { return }
        pending = await feed.pendingGroupJoinRequests(group, in: context)
        members = await feed.groupMembers(group, in: context)
    }

    private func approve(_ request: GroupJoinRequest) {
        guard !approving, let context = feed.context else { return }
        approving = true
        approvalFailed = false
        Task {
            let result = await feed.approveGroupJoinRequest(request, in: context)
            guard !Task.isCancelled, feed.isCurrent(context) else { return }
            if case .failure = result { approvalFailed = true }
            approving = false
        }
    }
}

private struct GroupApprovalRows: View {
    let pending: Result<[GroupJoinRequest], Error>?
    let approving: Bool
    let failed: Bool
    let approve: (GroupJoinRequest) -> Void

    var body: some View {
        if case .failure = pending {
            Text("groups.actionFailed").font(.caption)
                .accessibilityIdentifier("group-pending-failed")
        }
        if case .success(let requests) = pending, !requests.isEmpty {
            Text("groups.pending").font(.headline)
            ForEach(Array(requests.enumerated()), id: \.offset) { _, request in
                GroupApprovalRow(requester: request.requester(), enabled: !approving) {
                    approve(request)
                }
            }
        }
        if approving { Text("view.sending").font(.caption) }
        if failed {
            Text("groups.actionFailed").font(.caption)
                .accessibilityIdentifier("group-approval-failed")
        }
    }
}

struct GroupApprovalRow: View {
    let requester: String
    let enabled: Bool
    let approve: () -> Void

    var body: some View {
        Button(action: approve) {
            Text(
                String(
                    format: NSLocalizedString("groups.approveFor", comment: ""),
                    groupPeerLabel(requester)
                )
            )
        }
        .disabled(!enabled)
        .accessibilityIdentifier("group-approve-\(groupPeerLabel(requester))")
    }
}

private struct GroupWriteSheetPresenter: View {
    @ObservedObject var invites: GroupWriteState
    @ObservedObject var feed: ChatFeed
    let group: GroupView

    var body: some View {
        Color.clear.sheet(
            isPresented: Binding(
                get: { invites.kind != nil },
                set: { if !$0 { invites.cancel(invites.opening) } }
            )
        ) {
            GroupWriteSheet(state: invites, feed: feed, groupId: group.groupId)
        }
    }
}
