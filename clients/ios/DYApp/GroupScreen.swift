import SwiftUI

struct GroupReadID: Hashable {
    let owner: UUID
    let groupId: Data
    let version: Int
}

struct GroupScreen: View {
    let group: GroupView
    @ObservedObject var feed: ChatFeed
    let back: () -> Void
    @State private var snapshot: Result<GroupSnapshot, Error>?

    var body: some View {
        ScrollingForm {
            Button("view.back", action: back).accessibilityIdentifier("group-back")
            Text(group.name).font(.headline)
            if !group.description.isEmpty { Text(group.description) }
            GroupAdministration(group: group, feed: feed)
            switch snapshot {
            case nil:
                Text("view.loading").font(.caption)

            case .failure:
                Text("groups.loadFailed").accessibilityIdentifier("groups-load-failed")

            case .success(let snapshot):
                GroupContent(snapshot: snapshot)
            }
        }
        .accessibilityIdentifier("group-history")
        .task(id: GroupReadID(owner: feed.owner, groupId: group.groupId, version: feed.version)) {
            snapshot = nil
            await read()
        }
    }

    private func read() async {
        guard let context = feed.context else { return }
        let result = await feed.groupSnapshot(group, in: context)
        let completed = await completeGroupRead(
            result,
            current: !Task.isCancelled && feed.isCurrent(context)
        ) {
            _ = await feed.markGroupRead(group, in: context)
        }
        guard !Task.isCancelled, feed.isCurrent(context) else { return }
        snapshot = completed
    }
}

struct GroupContent: View {
    let snapshot: GroupSnapshot

    var body: some View {
        ForEach(snapshot.messages, id: \.id) { message in
            VStack(alignment: .leading) {
                Text(groupPeerLabel(message.author)).font(.caption)
                Text(message.text ?? NSLocalizedString("chats.deleted", comment: ""))
            }
            .accessibilityIdentifier("group-message")
        }
        ForEach(snapshot.events, id: \.eventOrder) { event in
            VStack(alignment: .leading) {
                Text("groups.feed").font(.caption)
                Text(groupEventText(event))
            }
            .accessibilityIdentifier("group-event")
        }
        ForEach(snapshot.mentions, id: \.messageId) { mention in
            VStack(alignment: .leading) {
                Text("groups.mentions").font(.caption)
                Text(groupPeerLabel(mention.author))
                if mention.unread { Text("groups.unreadMention").font(.caption) }
            }
            .accessibilityIdentifier("group-mention")
        }
    }
}

func groupPeerLabel(_ peer: String) -> String { "@\(peer.suffix(6))" }

func groupEventText(_ event: GroupSystemEvent) -> String {
    let target = event.target.map(groupPeerLabel) ?? groupPeerLabel(event.actor)
    let action: String
    switch event.kind {
    case .created:
        action = NSLocalizedString("groups.event.created", comment: "")

    case .memberAdded:
        action = String(
            format: NSLocalizedString("groups.event.memberAdded", comment: ""), target)

    case .memberRemoved:
        action = String(
            format: NSLocalizedString("groups.event.memberRemoved", comment: ""), target)

    case .memberBanned:
        action = String(
            format: NSLocalizedString("groups.event.memberBanned", comment: ""), target)

    case .neutral:
        action = NSLocalizedString("groups.event.neutral", comment: "")
    }
    return "\(groupPeerLabel(event.actor)) \(action)"
}
