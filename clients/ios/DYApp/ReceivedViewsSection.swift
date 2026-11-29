import SwiftUI

struct ReceivedViewsScreen: View {
    @ObservedObject var feed: ChatFeed
    @State private var profile: String?
    @State private var chat: String?

    var body: some View {
        Group {
            if let profile {
                FoundProfileView(
                    peer: profile, known: nil, feed: feed,
                    back: { self.profile = nil },
                    message: { showChat(profile) },
                    openChat: showChat, blocked: clearRoute
                )
                .id(profile)
            } else if let chat {
                ChatView(
                    feed: feed, peer: chat,
                    profile: { self.profile = chat },
                    openProfile: { self.profile = $0 },
                    back: { self.chat = nil },
                    blocked: { self.chat = nil }
                )
                .id(chat)
            } else {
                ScrollingForm {
                    ReceivedViewsSection(feed: feed) { self.profile = $0 }
                }
            }
        }
        .navigationTitle("privacy.views.received.title")
    }

    private func clearRoute() {
        (profile, chat) = (nil, nil)
    }

    private func showChat(_ peer: String) {
        (profile, chat) = (nil, peer)
    }
}

struct ReceivedViewsSection: View {
    @ObservedObject var feed: ChatFeed
    let open: (String) -> Void
    @State private var rows: [ReceivedProfileView]?
    @State private var busy = false
    @State private var failed = false
    @State private var expanded = true
    @State private var opening = UUID()

    var body: some View {
        let expected = opening
        let context = feed.context
        DisclosureGroup(
            "privacy.views.received.title",
            isExpanded: Binding<Bool>(get: { expanded }, set: { value in setExpanded(value) })
        ) {
            Text("privacy.views.received.hint").font(.caption)
            if let rows {
                ForEach(rows, id: \.peerId) { row in
                    Button {
                        guard let context, feed.isCurrent(context), opening == expected, expanded,
                            self.rows?.contains(where: { $0.peerId == row.peerId }) == true
                        else { return }
                        open(row.peerId)
                    } label: {
                        VStack(alignment: .leading) {
                            Text(verbatim: row.peerId)
                            Text(verbatim: row.utcDate).font(.caption)
                        }
                    }
                    .accessibilityIdentifier("received-view-" + row.peerId)
                }
                if rows.isEmpty {
                    Text("privacy.views.empty").accessibilityIdentifier("received-views-empty")
                }
            }
            if busy {
                ProgressView("privacy.views.loading").accessibilityIdentifier(
                    "received-views-loading")
            }
            if failed {
                Text("privacy.views.failed").accessibilityIdentifier("received-views-error")
            }
            Button("privacy.views.refresh") {
                guard let context else { return }
                Task { await refresh(context, opening: expected) }
            }
            .disabled(busy || context == nil)
            .accessibilityIdentifier("received-views-refresh")
        }
        // Tag the rows individually so the disclosure group cannot replace their identifiers.
        .task(id: feed.owner) {
            if expanded, let context { await refresh(context, opening: opening) }
        }
        .onChange(of: feed.version) { _ in
            guard expanded, let context else { return }
            Task { await refresh(context, opening: expected) }
        }
        .onDisappear {
            opening = UUID()
            busy = false
        }
    }

    private func setExpanded(_ value: Bool) {
        guard expanded != value else { return }
        opening = UUID()
        busy = false
        expanded = value
        if value, let context = feed.context {
            let expected = opening
            Task { await refresh(context, opening: expected) }
        }
    }

    private func refresh(_ context: ChatFeed.Context, opening expected: UUID) async {
        guard feed.isCurrent(context), opening == expected, expanded, !busy, !Task.isCancelled
        else { return }
        busy = true
        while !Task.isCancelled && expanded {
            let version = feed.version
            let result = await feed.call(context) { try $0.receivedProfileViews() }
            guard opening == expected, feed.isCurrent(context) else { return }
            guard !Task.isCancelled else { break }
            apply(result)
            // A feed update during the read may have been skipped while busy.
            if feed.version == version { break }
        }
        busy = false
    }

    private func apply(_ result: Result<[ReceivedProfileView], Error>) {
        switch result {
        case let .success(read):
            rows = read
            failed = false

        case .failure:
            failed = true
        }
    }
}
