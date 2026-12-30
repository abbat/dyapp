import SwiftUI

struct GroupWriteButtons: View {
    @ObservedObject var state: GroupWriteState

    var body: some View {
        HStack {
            Button("groups.create") { state.show(.create) }
                .disabled(state.busy)
                .accessibilityIdentifier("group-create")
            Button("groups.join") { state.show(.join) }
                .disabled(state.busy)
                .accessibilityIdentifier("group-join")
        }
    }
}

struct GroupWriteSheet: View {
    @ObservedObject var state: GroupWriteState
    @ObservedObject var feed: ChatFeed
    let groupId: Data?
    @State private var draft = GroupWriteDraft()

    var body: some View {
        if let kind = state.kind {
            let expected = state.opening
            ScrollView {
                VStack(alignment: .leading, spacing: DesignSpacing.regular) {
                    Text(groupWriteTitle(kind)).font(.headline)
                    if state.submitted {
                        GroupWriteSuccess(kind: kind, link: state.inviteLink)
                    } else {
                        GroupWriteFields(kind: kind, draft: $draft, busy: state.busy)
                        if let validation = draft.validation {
                            Text(validation).font(.caption)
                                .accessibilityIdentifier("group-action-validation")
                        }
                        if state.failed {
                            Text("groups.actionFailed").font(.caption)
                                .accessibilityIdentifier("group-action-failed")
                        }
                        if state.busy { Text("view.sending").font(.caption) }
                    }
                    HStack {
                        Spacer()
                        if !state.submitted {
                            Button("search.cancel") { state.cancel(expected) }
                                .disabled(state.busy)
                                .accessibilityIdentifier("group-action-cancel")
                        }
                        Button(state.submitted ? "search.cancel" : groupWriteTitle(kind)) {
                            if state.submitted {
                                state.cancel(expected)
                            } else {
                                submit(kind, expected: expected)
                            }
                        }
                        .disabled(state.busy)
                        .accessibilityIdentifier("group-action-confirm")
                    }
                }
                .padding()
                .frame(minWidth: 320)
                .accessibilityIdentifier("group-action-dialog")
            }
            .id(expected)
            .onDisappear { state.retire(expected) }
        }
    }

    private func submit(_ kind: GroupWriteKind, expected: UUID) {
        guard let input = draft.input(kind), state.admit(expected) else { return }
        Task {
            guard let context = feed.context else {
                state.complete(expected, result: .failure(IdentitySlotError.peerIDMismatch))
                return
            }
            let result = await feed.execute(input, groupId: groupId, in: context)
            state.complete(expected, result: result)
        }
    }
}

private struct GroupWriteFields: View {
    let kind: GroupWriteKind
    @Binding var draft: GroupWriteDraft
    let busy: Bool

    var body: some View {
        switch kind {
        case .create:
            TextField("groups.name", text: $draft.first)
                .disabled(busy).accessibilityIdentifier("group-name")
            TextField("groups.description", text: $draft.second)
                .disabled(busy).accessibilityIdentifier("group-description")
            TextField("groups.initialMembers", text: $draft.members)
                .disabled(busy).accessibilityIdentifier("group-members")
            Text("groups.initialMembersHint").font(.caption)

        case .join:
            TextField("groups.inviteLink", text: $draft.first)
                .disabled(busy).accessibilityIdentifier("group-link")

        case .add:
            TextField("groups.peerId", text: $draft.first)
                .disabled(busy).accessibilityIdentifier("group-peer")

        case .member:
            EmptyView()

        case .invite:
            TextField("groups.maxUses", text: $draft.first)
                .disabled(busy)
                .accessibilityIdentifier("group-max-uses")
                .keyboardType(.numberPad)
            Toggle("groups.approval", isOn: $draft.approval)
                .disabled(busy)
                .accessibilityIdentifier("group-approval")
        }
    }
}

private struct GroupWriteSuccess: View {
    let kind: GroupWriteKind
    let link: String?

    var body: some View {
        switch kind {
        case .create, .add, .member:
            EmptyView()

        case .join:
            Text("groups.joinSubmitted").accessibilityIdentifier("group-action-success")

        case .invite:
            Text("groups.inviteCreated").accessibilityIdentifier("group-action-success")
            if let link {
                Text(link).textSelection(.enabled).accessibilityIdentifier("group-invite-link")
                Button("action.copy") { copyGroupInvite(link) }
                    .accessibilityIdentifier("group-invite-copy")
            }
        }
    }
}

private func groupWriteTitle(_ kind: GroupWriteKind) -> LocalizedStringKey {
    switch kind {
    case .create:
        "groups.create"

    case .join:
        "groups.join"

    case .add:
        "groups.addMember"

    case .member:
        "groups.members"

    case .invite:
        "groups.createInvite"
    }
}

func copyGroupInvite(_ link: String) {
    UIPasteboard.general.string = link
}
