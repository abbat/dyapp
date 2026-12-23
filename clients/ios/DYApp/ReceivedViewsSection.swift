import SwiftUI

struct ReceivedViewsScreen: View {
    @Environment(\.dismiss) private var dismiss
    @ObservedObject var feed: ChatFeed
    @State private var profile: String?
    @State private var chat: String?

    var body: some View {
        Group {
            if let profile {
                FoundProfileView(
                    peer: profile, known: nil, feed: feed,
                    backTitle: "profile.navigation.back",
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
                VStack {
                    Button("receivedViews.close") { dismiss() }
                        .accessibilityIdentifier("received-views-close")
                    Text("privacy.views.received.title").font(.headline)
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
    @State private var opening = UUID()

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: DesignSpacing.regular) { rowsSection }
                .padding()
        }
        .task(id: feed.owner) {
            if let context = feed.context { await refresh(context, opening: opening) }
        }
        .onChange(of: feed.version) { _ in
            guard let context = feed.context else { return }
            let expected = opening
            Task { await refresh(context, opening: expected) }
        }
        .onDisappear {
            opening = UUID()
            busy = false
        }
    }

    private var rowsSection: some View {
        let expected = opening
        let context = feed.context
        return Section {
            Text("privacy.views.received.hint").font(.caption)
            if let rows {
                ForEach(rows, id: \.peerId) { row in
                    Button {
                        guard let context, feed.isCurrent(context),
                            self.rows?.contains(where: { $0.peerId == row.peerId }) == true
                        else { return }
                        open(row.peerId)
                    } label: {
                        VStack(alignment: .leading) {
                            Text(verbatim: row.peerId)
                            Text(verbatim: row.utcDate).font(.caption)
                        }
                        .frame(maxWidth: .infinity, alignment: .leading)
                        .padding(.vertical, DesignSpacing.compact)
                        .contentShape(Rectangle())
                    }
                    .buttonStyle(.borderedProminent)
                    .accessibilityLabel(Text(verbatim: "\(row.peerId), \(row.utcDate)"))
                    .accessibilityIdentifier("received-view-" + row.peerId)
                    #if DEBUG
                        .modifier(ProfileShareTextSize(fixture: "--ui-test-chat-peer-views"))
                    #endif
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
    }

    private func refresh(_ context: ChatFeed.Context, opening expected: UUID) async {
        guard feed.isCurrent(context), opening == expected, !busy, !Task.isCancelled
        else { return }
        busy = true
        while !Task.isCancelled {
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
        #if IOS_UI_FIXTURES
            traceHistory(result)
        #endif
        switch result {
        case let .success(read):
            rows = read
            failed = false

        case .failure:
            failed = true
        }
    }

    #if IOS_UI_FIXTURES
        private func traceHistory(_ result: Result<[ReceivedProfileView], Error>) {
            guard ProcessInfo.processInfo.arguments.contains("--ui-test-chat-peer-views") else {
                return
            }
            switch result {
            case let .success(read) where rows?.count != read.count || failed:
                NSLog("ChatTestPeer receiver history count: %d", read.count)

            case .failure where !failed:
                NSLog("ChatTestPeer receiver history read failed")

            default:
                break
            }
        }
    #endif
}
