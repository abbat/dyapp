import SwiftUI

/// The people this identity blocked, then those it passed on.
struct PeopleSections: View {
    @ObservedObject var feed: ChatFeed
    var open: ((PeopleCollection) -> Void)?

    var body: some View {
        section(.blocked, open: open)
        section(.passed, open: open)
    }

    func detail(_ collection: PeopleCollection) -> some View {
        ScrollingForm { section(collection, linked: false) }
    }

    @ViewBuilder private func section(
        _ collection: PeopleCollection, linked: Bool = true,
        open: ((PeopleCollection) -> Void)? = nil
    ) -> some View {
        switch collection {
        case .blocked:
            PeopleSection(
                feed: feed, tag: "blocked", undoTag: "unblock", title: "settings.blocked",
                hint: "settings.blockedHint",
                none: "settings.blockedNone", failure: "settings.blockedFailed",
                undo: "settings.unblock",
                canRetry: true, list: { try $0.blockedPeers() },
                change: { try $0.unblock(peerId: $1) },
                linked: linked, open: open.map { action in { action(collection) } }
            )

        case .passed:
            PeopleSection(
                feed: feed, tag: "passed", undoTag: "unpass", title: "settings.passed",
                hint: "settings.passedHint",
                none: "settings.passedNone", failure: "settings.passedFailed",
                undo: "settings.unpass",
                canRetry: false, list: { try $0.passedPeers() },
                change: { _ = try $0.setPassed(peerId: $1, passed: false) }, linked: linked,
                open: open.map { action in { action(collection) } }
            )
        }
    }
}

enum PeopleCollection: String, Identifiable {
    case blocked, passed

    var id: String { rawValue }
}
