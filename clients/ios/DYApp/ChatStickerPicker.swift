import SwiftUI
import UniformTypeIdentifiers

struct StickerEvidenceTextSize: ViewModifier {
    enum Fixture {
        case chatActions, forwarding, linkHost, privateProfile, stickerImport

        #if DEBUG
            var launchArgument: String {
                switch self {
                case .chatActions:
                    "--ui-test-chat-actions-evidence"

                case .forwarding:
                    "--ui-test-forwarding-evidence"

                case .linkHost:
                    "--ui-test-link-host-evidence"

                case .privateProfile:
                    "--ui-test-private-profile-evidence"

                case .stickerImport:
                    "--ui-test-sticker-import-evidence"
                }
            }
        #endif
    }

    #if DEBUG
        @Environment(\.sizeCategory) private var size
        private let fixture: Fixture?
    #endif

    init(fixture: Fixture? = nil) {
        #if DEBUG
            self.fixture = fixture
        #endif
    }

    func body(content: Content) -> some View {
        #if DEBUG
            let captures =
                fixture.map { ProcessInfo.processInfo.arguments.contains($0.launchArgument) }
                ?? false
            if ChatTestPeer.pausesStickerResponse || captures {
                content.accessibilityValue(
                    size == .accessibilityMedium ? "accessibility-medium" : "")
            } else {
                content
            }
        #else
            content
        #endif
    }
}

@MainActor
struct ChatStickerPicker: View {
    private struct Opening: Identifiable {
        let id = UUID()
        let context: ChatFeed.Context
        let peer: String
    }

    @ObservedObject var feed: ChatFeed
    let context: ChatFeed.Context
    let peer: String
    let disabled: Bool
    @State private var opening: Opening?

    var body: some View {
        Button("sticker.picker.title") {
            guard feed.isCurrent(context) else { return }
            opening = Opening(context: context, peer: peer)
        }
        .disabled(disabled)
        .accessibilityIdentifier("chat-sticker-picker")
        .sheet(item: $opening) { captured in
            RecentStickersSheet(feed: feed, context: captured.context, peer: captured.peer)
        }
    }
}

@MainActor
private struct RecentStickersSheet: View {
    @Environment(\.dismiss) private var dismiss
    @ObservedObject var feed: ChatFeed
    let context: ChatFeed.Context
    let peer: String
    @State private var entries: [RecentStickerPickerEntry] = []
    @State private var packs: [SavedStickerPackEntry] = []
    @State private var packCursor: Data?
    @State private var packsLoaded = false
    @State private var packLoadFailed = false
    @State private var selectedPack: Data?
    @State private var cursor: UInt32? = 0
    @State private var pageLoadFailed = false
    @State private var busy = false
    @State private var committed = false
    @State private var status: ChatStatus?

    var body: some View {
        ScrollingForm {
            Text("sticker.picker.title").font(.headline)
                .accessibilityAddTraits(.isHeader)
                .accessibilityIdentifier("chat-sticker-title")
            if busy { ProgressView() }
            if let status {
                Text(LocalizedStringKey(status.key))
                    .accessibilityIdentifier(
                        committed ? "chat-sticker-queued" : "chat-sticker-failed")
            }
            if !committed {
                if pageLoadFailed { Text("sticker.picker.pageFailed") }
                if selectedPack != nil {
                    Button("sticker.picker.backToRecent") { selectPack(nil) }
                        .disabled(busy)
                        .accessibilityIdentifier("chat-sticker-back-to-recent")
                } else {
                    ForEach(packs, id: \.packId) { pack in
                        if case let .ready(name, _) = pack.state {
                            Button {
                                selectPack(pack.packId)
                            } label: {
                                Text(verbatim: name)
                            }
                            .disabled(busy)
                        }
                    }
                    if packLoadFailed {
                        Text("sticker.manager.unconfirmed")
                    }
                    if !packsLoaded || packCursor != nil {
                        Button(LocalizedStringKey(packLoadFailed ? "search.retry" : "search.more"))
                        {
                            Task { await loadPacks() }
                        }
                        .disabled(busy)
                    }
                }
                ForEach(entries.indices, id: \.self) { index in
                    let entry = entries[index]
                    Button {
                        send(entry)
                    } label: {
                        HStack {
                            let sticker = entry.sticker
                            if let image = stickerImage(
                                width: sticker.width, height: sticker.height, pixels: sticker.pixels
                            ) {
                                image.resizable().scaledToFit().frame(width: 48, height: 48)
                                    .accessibilityHidden(true)
                            }
                            Text(verbatim: "\(sticker.emoji) \(entry.packName)")
                        }
                    }
                    .disabled(busy)
                    .modifier(StickerEvidenceTextSize())
                }
                if let cursor, !busy {
                    Button(LocalizedStringKey(pageLoadFailed ? "search.retry" : "search.more")) {
                        Task { await load(cursor) }
                    }
                } else if entries.isEmpty, !busy, selectedPack == nil {
                    Text("stickerPicker.noRecent")
                        .accessibilityIdentifier("chat-sticker-empty")
                }
            }
            StickerImportSection(feed: feed, context: context)
            Button("search.cancel") { dismiss() }.disabled(busy)
                .accessibilityIdentifier("chat-sticker-cancel")
        }
        .interactiveDismissDisabled(busy)
        .task {
            await load(0)
            await loadPacks()
        }
        .onChange(of: feed.owner) { _ in
            if !feed.isCurrent(context) { dismiss() }
        }
    }

    private func selectPack(_ pack: Data?) {
        selectedPack = pack
        cursor = 0
        pageLoadFailed = false
        entries = []
        status = nil
        Task { await load(0) }
    }

    private func loadPacks() async {
        guard !busy, !packsLoaded || packCursor != nil else { return }
        busy = true
        let after = packCursor
        let result = await feed.call(context) { try $0.savedStickerPacks(after: after) }
        guard !Task.isCancelled, feed.isCurrent(context) else { return }
        busy = false
        switch result {
        case let .success(page):
            packs.append(contentsOf: page.entries)
            packCursor = page.next
            packsLoaded = true
            packLoadFailed = false

        case .failure:
            packLoadFailed = true
        }
    }

    private func load(_ after: UInt32) async {
        guard !busy, cursor == after else { return }
        busy = true
        let pack = selectedPack
        let result = await feed.call(context) { chats in
            guard let pack else { return try chats.recentStickerPage(after: after) }
            let page = try chats.savedStickerPage(packId: pack, after: after)
            return RecentStickerPickerPage(
                entries: page.entries.map {
                    RecentStickerPickerEntry(packId: pack, packName: page.name, sticker: $0)
                },
                next: page.next)
        }
        guard !Task.isCancelled, feed.isCurrent(context) else { return }
        busy = false
        switch result {
        case let .success(page):
            entries.append(contentsOf: page.entries)
            cursor = page.next
            pageLoadFailed = false

        case .failure:
            pageLoadFailed = true
        }
    }

    private func send(_ entry: RecentStickerPickerEntry) {
        guard !busy, !committed, feed.isCurrent(context) else { return }
        busy = true
        let pack = entry.packId
        let index = entry.sticker.index
        let target = peer
        Task {
            let result = await feed.call(context) {
                try $0.submitSavedSticker(peerId: target, packId: pack, index: index)
            }
            guard feed.isCurrent(context) else { return }
            busy = false
            status = chatSendStatus(result)
            if case .success = result {
                committed = true
                if status == nil { dismiss() }
                await feed.read()
            }
        }
    }
}


@MainActor
struct StickerImportSection: View {
    @ObservedObject var feed: ChatFeed
    let context: ChatFeed.Context
    @State private var choosing = false
    @State private var initialReadComplete = false
    @State private var working = false
    @State private var failed = false
    @State private var saved = false
    @State private var packs: [SavedStickerPackEntry] = []
    @State private var next: Data?
    @State private var removing: Data?
    @State private var confirmRemoval = false
    var body: some View {
        Section {
            Button("stickers.import") {
                guard canChooseFile else { return }
                choosing = true
            }
            .disabled(!canChooseFile)
            .accessibilityIdentifier("sticker-import")
            ForEach(packs, id: \.packId) { pack in
                HStack {
                    if case let .ready(name, _) = pack.state {
                        Text(verbatim: name).accessibilityIdentifier("sticker-manager-pack-name")
                            .modifier(
                                StickerEvidenceTextSize(
                                    fixture: .stickerImport))
                    } else {
                        Text("stickers.unreadable")
                    }
                    Button("sticker.manager.confirm", role: .destructive) {
                        removing = pack.packId
                        confirmRemoval = true
                    }
                    .disabled(working)
                    .accessibilityIdentifier("sticker-manager-remove")
                    .modifier(StickerEvidenceTextSize())
                }
            }
            if let next {
                Button("search.more") { reload(after: next) }.disabled(working)
            }
            if working { ProgressView() }
            if failed {
                Text("sticker.manager.unconfirmed").accessibilityIdentifier(
                    "sticker-manager-unconfirmed"
                )
                .modifier(StickerEvidenceTextSize(fixture: .stickerImport))
                Button("search.retry") { reload() }.disabled(working)
            }
            if saved { Image(systemName: "checkmark").accessibilityLabel(Text("stickers.import")) }
        }
        .fileImporter(
            isPresented: $choosing,
            allowedContentTypes: [UTType(filenameExtension: "tar") ?? .archive]
        ) { result in
            guard !working, feed.isCurrent(context), case let .success(url) = result else { return }
            failed = false
            saved = false
            working = true
            Task {
                defer { working = false }
                guard let outcome = await importArchive(url), feed.isCurrent(context) else {
                    return
                }
                await refresh()
                guard feed.isCurrent(context) else { return }
                if case .success = outcome { saved = true } else { failed = true }
            }
        }
        .task(id: context.owner) {
            await reloadPage()
            if !Task.isCancelled { initialReadComplete = true }
        }
        .confirmationDialog("sticker.manager.confirm", isPresented: $confirmRemoval) {
            Button("sticker.manager.confirm", role: .destructive) { remove() }
            Button("search.cancel", role: .cancel) { removing = nil }
        } message: {
            if let removing {
                let packID = removing.map { String(format: "%02x", $0) }.joined()
                Text("sticker.manager.removeBody") + Text(verbatim: "\n\n" + packID)
            }
        }
        .onChange(of: feed.owner) { _ in
            packs = []
            next = nil
            removing = nil
            confirmRemoval = false
            choosing = false
            saved = false
            failed = false
        }
    }

    private var canChooseFile: Bool {
        initialReadComplete && !working && !choosing && feed.isCurrent(context)
    }

    private func reload(after: Data? = nil) {
        Task { await reloadPage(after: after) }
    }

    private func reloadPage(after: Data? = nil) async {
        guard !working, !choosing, feed.isCurrent(context) else { return }
        working = true
        defer { working = false }
        await refresh(after: after)
    }

    private func refresh(after: Data? = nil) async {
        guard feed.isCurrent(context) else { return }
        let result = await feed.call(context) { try $0.savedStickerPacks(after: after) }
        guard !Task.isCancelled, feed.isCurrent(context) else { return }
        switch result {
        case let .success(page):
            packs = (after == nil ? [] : packs) + page.entries
            next = page.next
            failed = false

        case .failure:
            failed = true
        }
    }

    func importArchive(_ url: URL) async -> Result<SavedStickerPackImport, Error>? {
        guard feed.isCurrent(context) else { return nil }
        return await feed.call(context) { chats in
            let archive = try PhotoPrep.read(url, limit: stickerImportByteLimit())
            return try chats.importStickerPack(archive: archive)
        }
    }

    private func remove() {
        guard !working, let pack = removing, feed.isCurrent(context) else { return }
        removing = nil
        working = true
        Task {
            defer { working = false }
            guard let result = await removePack(pack), feed.isCurrent(context) else { return }
            await refresh()
            guard feed.isCurrent(context) else { return }
            if case .failure = result { failed = true }
        }
    }

    func removePack(_ pack: Data) async -> Result<Bool, Error>? {
        guard feed.isCurrent(context) else { return nil }
        let identity = context.identity
        return await IdentityIO.performBlocking {
            Result {
                let registry = try RustBridge.identityStore().registry
                let operation = try registry.operation(
                    id: identity.candidate.location.marker, expectedPeer: identity.peerId)
                return try operation.removeSavedStickerPack(packId: pack)
            }
        }
    }
}
