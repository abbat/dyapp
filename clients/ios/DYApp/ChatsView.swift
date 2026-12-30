import SwiftUI

/// Liked you and message requests with counts from local data, then the conversations.
struct ChatsView: View {
    @ObservedObject var feed: ChatFeed
    // Swapped in by state: a navigation link in the macOS 12 detail column would leave no way back.
    @State private var opened: OpenedProfile?
    @State private var chat: String?
    @State private var group: GroupView?
    @StateObject private var writes = GroupWriteState()

    private var requests: [ChatRow] { feed.rows.filter { $0.state == .requestReceived } }
    private var conversations: [ChatRow] { feed.rows.filter { $0.state != .requestReceived } }

    var body: some View {
        Group {
            // The page goes over the chat that opened it, and its back leads there.
            if let opened {
                FoundProfileView(
                    peer: opened.peer, known: opened.known, feed: feed,
                    backTitle: "profile.navigation.back",
                    back: { self.opened = nil },
                    message: {
                        chat = opened.peer
                        self.opened = nil
                    },
                    openChat: {
                        chat = $0
                        self.opened = nil
                    },
                    blocked: {
                        chat = nil
                        self.opened = nil
                    }
                )
                .id([feed.owner.uuidString, opened.peer])
            } else if let group {
                GroupScreen(group: group, feed: feed) { self.group = nil }
                    .id([feed.owner.uuidString, group.groupId.base64EncodedString()])
            } else if let chat {
                ChatView(
                    feed: feed, peer: chat,
                    profile: { opened = OpenedProfile(peer: chat, known: nil) },
                    openProfile: { opened = OpenedProfile(peer: $0, known: nil) },
                    back: { self.chat = nil },
                    blocked: { self.chat = nil }
                )
                .id([feed.owner.uuidString, chat])
                #if DEBUG
                    .task(id: chat) { ChatTestPeer.chatOpenedForPresence() }
                #endif
            } else {
                list
            }
        }
        .task(id: feed.likedOpen ? feed.liked : nil) { await feed.fetchLiked() }
        .task(id: feed.rows.map(\.peerId).sorted()) {
            await feed.loadNames(feed.rows.map(\.peerId))
        }
        .onChange(of: feed.owner) { _ in group = nil }
        .sheet(
            isPresented: Binding(
                get: { writes.kind != nil },
                set: { if !$0 { writes.cancel(writes.opening) } }
            )
        ) {
            GroupWriteSheet(state: writes, feed: feed, groupId: nil)
        }
    }

    private var list: some View {
        ScrollingForm {
            if let block = feed.blocked { BlockedNote(block: block) }
            ChatsExpandRow(
                id: "chats-liked", title: "chats.liked", text: "chats.likedText",
                count: feed.liked.count, open: $feed.likedOpen
            )
            if feed.likedOpen {
                LikedList(liked: feed.liked, fetch: feed.likedProfiles, photos: feed.photos) {
                    opened = OpenedProfile(peer: $0.peerId, known: $0)
                }
            }
            ChatsExpandRow(
                id: "chats-requests", title: "chats.requests", text: "chats.requestsText",
                count: requests.count, open: $feed.requestsOpen
            )
            if feed.requestsOpen {
                if requests.isEmpty {
                    Text("chats.noRequests").font(.caption).accessibilityIdentifier(
                        "chats-no-requests")
                }
                rows(requests, prefix: "request")
            }
            GroupWriteButtons(state: writes)
            if !feed.groups.isEmpty {
                Text("groups.title").font(.headline)
                ForEach(Array(feed.groups.enumerated()), id: \.element.groupId) { index, group in
                    Button {
                        self.group = group
                    } label: {
                        VStack(alignment: .leading) {
                            Text(group.name)
                            if !group.description.isEmpty { Text(group.description).font(.caption) }
                        }
                    }
                    .buttonStyle(.plain)
                    .accessibilityIdentifier("group-\(index + 1)")
                }
            }
            Text("chats.conversations").font(.headline)
            if conversations.isEmpty {
                Text("chats.empty").accessibilityIdentifier("chats-empty")
            }
            rows(conversations, prefix: "chat")
            Text("chats.identity").font(.caption).accessibilityIdentifier("chats-identity")
        }
    }

    private func rows(_ rows: [ChatRow], prefix: String) -> some View {
        ForEach(Array(rows.enumerated()), id: \.element.peerId) { index, row in
            Button {
                group = nil
                chat = row.peerId
            } label: {
                ChatListRow(
                    row: row, contact: feed.names[row.peerId],
                    photos: feed.photos, photo: feed.names[row.peerId]?.photo,
                    activeRecently: feed.activePeers.contains(row.peerId))
            }
            .buttonStyle(.plain)
            .accessibilityIdentifier("\(prefix)-\(index + 1)")
            .modifier(StickerEvidenceTextSize(fixture: .chatActions))
        }
    }
}

/// A peer's page to show; a chat knows only the peer, so the page fetches the profile.
struct OpenedProfile {
    let peer: String
    let known: FoundProfile?
}

extension ChatBlock {
    /// The line that tells how the token revocation went.
    var revocationKey: String {
        switch revocation {
        case .notNeeded:
            return "chats.blockedNotNeeded"

        case .pending:
            return "chats.blockedPending"

        case .confirmed:
            return "chats.blockedConfirmed"
        }
    }
}

/// The last block's outcome: a pending revocation says why; the block itself holds either way.
private struct BlockedNote: View {
    let block: ChatBlock

    var body: some View {
        Text(LocalizedStringKey(block.revocationKey)).font(.caption).accessibilityIdentifier(
            "chats-blocked-note"
        )
        .modifier(StickerEvidenceTextSize(fixture: .chatActions))
        if block.revocation == .pending, let detail = block.detail {
            DiagnosticDetails(text: detail, identifier: "chats-blocked-details")
        }
    }
}

/// A row that opens or closes the list below it and tells how many it holds.
private struct ChatsExpandRow: View {
    let id: String
    let title: LocalizedStringKey
    let text: LocalizedStringKey
    let count: Int
    @Binding var open: Bool

    var body: some View {
        Button {
            open.toggle()
        } label: {
            HStack {
                VStack(alignment: .leading) {
                    Text(title).font(.headline)
                    Text(text).font(.caption)
                }
                Spacer()
                Text(verbatim: String(count))
            }
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityValue(Text(verbatim: String(count)))
        .accessibilityAddTraits(open ? .isSelected : [])
        .accessibilityIdentifier(id)
    }
}

/// Closing and opening the list fetches again, so a failure needs no retry button of its own.
private struct LikedList: View {
    let liked: [String]
    let fetch: Result<[FoundProfile], Error>?
    let photos: PeerPhotos
    let open: (FoundProfile) -> Void

    var body: some View {
        if liked.isEmpty {
            Text("chats.none").font(.caption).accessibilityIdentifier("chats-none")
        } else if let fetch {
            switch fetch {
            case let .success(found):
                profiles(found)

            case let .failure(error):
                Text("chats.likedLoadFailed").accessibilityIdentifier("chats-liked-status")
                DiagnosticDetails(
                    text: String(describing: error), identifier: "chats-liked-details")
            }
        } else {
            Text("view.loading").font(.caption)
        }
    }

    /// The fetch can be older than the IDs, so a peer who left the list leaves at once.
    @ViewBuilder
    private func profiles(_ found: [FoundProfile]) -> some View {
        let shown = found.filter { liked.contains($0.peerId) }
        ForEach(Array(shown.enumerated()), id: \.element.peerId) { index, profile in
            Button {
                open(profile)
            } label: {
                SearchResultRow(found: profile, photos: photos)
            }
            .buttonStyle(.plain)
            .accessibilityIdentifier("liked-\(index + 1)")
        }
        if shown.count < liked.count { Text("chats.likedMissing").font(.caption) }
    }
}

struct ChatHeading: View {
    let peer: String
    let contact: ContactNameView?
    let activeRecently: Bool

    var body: some View {
        VStack(alignment: .leading) {
            ContactLabel(peer: peer, view: contact).font(.headline)
            if activeRecently { Text("chat.activeRecently").font(.caption) }
        }
    }
}

struct ChatListRow: View {
    @Environment(\.dynamicTypeSize) private var textSize
    let row: ChatRow
    let contact: ContactNameView?
    let photos: PeerPhotos
    let photo: Data?
    var activeRecently = false

    var body: some View {
        HStack {
            PeerAvatar(photos: photos, peer: row.peerId, hash: photo)
            details
        }
        // A click on the spacer between the name and the time did nothing without it.
        .contentShape(Rectangle())
        #if DEBUG && IOS_UI_FIXTURES
            .accessibilityElement(children: .contain)
        #else
            .accessibilityElement(children: .combine)
        #endif
    }

    @ViewBuilder
    private var details: some View {
        if textSize.isAccessibilitySize {
            VStack(alignment: .leading) {
                titleAndPreview
                metadata
            }
        } else {
            HStack {
                titleAndPreview
                metadata
            }
        }
    }

    private var titleAndPreview: some View {
        VStack(alignment: .leading) {
            ChatHeading(peer: row.peerId, contact: contact, activeRecently: activeRecently)
            Text(verbatim: chatListPreview(row.preview))
                .fixedSize(horizontal: false, vertical: true)
        }
        .frame(maxWidth: .infinity, alignment: .leading)
    }

    private var metadata: some View {
        VStack(alignment: textSize.isAccessibilitySize ? .leading : .trailing) {
            if let time = chatTime(row.preview.sentAtMs) { Text(verbatim: time).font(.caption) }
            if row.unreadCount > 0 {
                CountBadge(count: row.unreadCount, style: .accent)
                    .accessibilityIdentifier("chat-unread-" + row.peerId)
                    .accessibilityLabel(
                        Text(
                            verbatim: String(
                                format: NSLocalizedString("chats.unread", comment: ""),
                                String(row.unreadCount)
                            )
                        )
                    )
            }
            if row.muted {
                Text("chats.muted").font(.caption).accessibilityIdentifier("chat-muted")
            }
        }
    }
}

/// A local name; else the public name, its mark and the short Peer ID, as a public name is the
/// peer's own claim; else the short Peer ID.
func contactLabel(_ peer: String, _ view: ContactNameView?) -> String {
    let short = "@\(peer.suffix(6))"
    guard let name = view?.name, !name.isEmpty else { return short }
    guard let verified = view?.verified else { return name }
    let key = verified ? "contact.publicVerified" : "contact.publicUnverified"
    return String(format: NSLocalizedString(key, comment: ""), name, short)
}

/// The status of a failed profile fetch.
func profileLoadKey(_ error: Error) -> String {
    String(describing: error).contains("notConnected") ? "search.notConnected" : "view.loadFailed"
}

/// The peer whose profile a message shares: its whole text is the link.
func sharedProfile(_ message: ChatMessage) -> String? {
    guard !message.deleted, let text = message.text else { return nil }
    return profileLinkPeer(text: text)
}

func chatPreview(_ message: ChatMessage?) -> String {
    guard let message else { return NSLocalizedString("chats.noMessages", comment: "") }
    if message.deleted { return NSLocalizedString("chats.deleted", comment: "") }
    var text = message.text ?? ""
    if let shared = sharedProfile(message) {
        text = String(
            format: NSLocalizedString("chats.profileLink", comment: ""), "@\(shared.suffix(6))")
    }
    if message.forwarded {
        return String(format: NSLocalizedString("chats.forwarded", comment: ""), text)
    }
    return text
}

func chatTime(_ message: ChatMessage?) -> String? {
    chatTime(message?.sentAtMs)
}

private func chatTime(_ milliseconds: UInt64?) -> String? {
    guard let sent = milliseconds else { return nil }
    return Date(timeIntervalSince1970: Double(sent) / 1_000).formatted(
        date: .numeric, time: .shortened)
}
