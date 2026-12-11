import SwiftUI

/// One peer's page: the public fields, the likes and the quiet actions. The lists swap it in for
/// their form, because a navigation link in the macOS 12 detail column would leave no way back.
/// Your own profile can be shared but has no like, pass or block actions.
struct FoundProfileView: View {
    @ObservedObject var feed: ChatFeed
    @StateObject private var page: ProfilePage
    let backTitle: LocalizedStringKey
    let back: () -> Void
    let message: () -> Void
    let openChat: (String) -> Void
    let blocked: () -> Void

    private var own: Bool { page.peer == feed.me }

    var body: some View {
        ScrollingForm {
            Button(backTitle, action: back).accessibilityIdentifier("view-back")
            Text(verbatim: "@\(page.peer.suffix(6))").font(.headline)
            Text(verbatim: String(format: NSLocalizedString("search.peer", comment: ""), page.peer))
                .font(.caption)
                .textSelection(.enabled)
                .accessibilityIdentifier("view-peer")
                #if DEBUG
                    .modifier(ProfileShareTextSize(fixture: "--ui-test-chat-peer-views"))
                #endif
            if let found = page.found { PeerGallery(photos: feed.photos, found: found) }
            if !own {
                ProfileLikesBlock(page: page, message: message)
                ProfileVerificationBlock(page: page, feed: feed)
                ProfileFavoriteBlock(page: page)
                ProfileNoteBlock(page: page)
            }
            ProfileShareBlock(page: page, feed: feed, openChat: openChat)
            if own { ProfileActionStatus(page: page) }
            fields
            if !own { ProfileQuietActions(page: page, blocked: blocked) }
        }
        .task {
            guard !Task.isCancelled else { return }
            page.activate()
            let expected = page.opening
            await page.prepareViewDisclosure(opening: expected)
            guard !Task.isCancelled, page.current(expected) else { return }
            if !own {
                await page.resolveFavorite(change: false, opening: expected)
                guard !Task.isCancelled, page.current(expected) else { return }
                await page.resolveNote(.read, opening: expected)
            }
            guard !Task.isCancelled, page.current(expected) else { return }
            await page.load()
            guard !Task.isCancelled, page.current(expected) else { return }
            async let disclosure: Void = page.discloseShownProfile(opening: expected)
            if !own { await page.readLikes() }
            await disclosure
        }
        .onDisappear { page.retire() }
        // The feed counts its reads, so a like that a receive brought shows here.
        .task(id: feed.version) { if !own { await page.readLikes() } }
    }

    @ViewBuilder private var fields: some View {
        if let found = page.found {
            // A profile this client cannot project stays under its Peer ID alone, as in the results.
            let draft = ProfileRustDraftStore.values(from: found.draft)
            if let preview = try? ProfilePublicPreview(draft: draft.values, country: draft.country)
            {
                ProfilePublicRows(preview: preview, draft: draft)
            } else {
                Text("profile.noPublicFields")
            }
        } else if page.loading {
            Text("view.loading").accessibilityIdentifier("view-load")
        } else if let failure = page.loadFailure {
            Text(LocalizedStringKey(failure.key)).accessibilityIdentifier("view-load")
            if let details = failure.details, !details.isEmpty {
                DiagnosticDetails(text: details, identifier: "view-load-details")
            }
            retryButton
        } else if page.searched {
            Text("view.notFound").accessibilityIdentifier("view-load")
            retryButton
        }
    }

    private var retryButton: some View {
        Button("search.retry") {
            let expected = page.opening
            Task {
                await page.load()
                await page.discloseShownProfile(opening: expected)
            }
        }
        .accessibilityIdentifier("view-retry")
    }

    init(
        peer: String, known: FoundProfile?, feed: ChatFeed,
        backTitle: LocalizedStringKey = "view.back",
        back: @escaping () -> Void, message: @escaping () -> Void,
        openChat: @escaping (String) -> Void, blocked: @escaping () -> Void
    ) {
        self.feed = feed
        _page = StateObject(wrappedValue: ProfilePage(peer: peer, known: known, feed: feed))
        self.backTitle = backTitle
        self.back = back
        self.message = message
        self.openChat = openChat
        self.blocked = blocked
    }
}
