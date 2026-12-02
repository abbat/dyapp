import SwiftUI
import UniformTypeIdentifiers

/// A failed privacy preference read or save keeps the last value and says so.
struct PrivacyToggleSection: View {
    @ObservedObject var feed: ChatFeed
    var views = false
    @State private var enabled: Bool?
    @State private var busy = false
    @State private var failed = false

    var body: some View {
        Section {
            Toggle(
                LocalizedStringKey(views ? "privacy.views" : "receipts.toggle"),
                isOn: Binding(get: { enabled ?? false }, set: { save($0) })
            )
            .disabled(enabled == nil || busy)
            .accessibilityIdentifier(views ? "send-profile-views" : "send-read-receipts")
            .task(id: feed.owner) { await load() }
            Text(LocalizedStringKey(views ? "privacy.views.hint" : "receipts.hint")).font(.caption)
            if failed {
                Text(LocalizedStringKey(views ? "privacy.views.failed" : "receipts.failed"))
                    .font(.caption)
                    .accessibilityIdentifier(views ? "profile-views-error" : "receipts-error")
            }
        }
    }

    private func load() async {
        enabled = nil
        busy = false
        failed = false
        guard let context = feed.context else { return }
        let views = views
        let result = await feed.call(context) {
            try views ? $0.profileViewsEnabled() : $0.readReceipts()
        }
        guard !Task.isCancelled, feed.isCurrent(context) else { return }
        switch result {
        case let .success(value):
            enabled = value
            failed = false

        case .failure:
            failed = true
        }
    }

    private func save(_ value: Bool) {
        guard !busy, enabled != nil, let context = feed.context else { return }
        busy = true
        let views = views
        Task {
            let result = await feed.call(context) {
                if views {
                    try $0.setProfileViewsEnabled(enabled: value)
                } else {
                    try $0.setReadReceipts(enabled: value)
                }
            }
            guard feed.isCurrent(context) else { return }
            switch result {
            case .success:
                enabled = value
                failed = false

            case .failure:
                failed = true
            }
            busy = false
        }
    }
}

#if DEBUG && IOS_UI_FIXTURES
    private struct PhotoPolicyEvidence: ViewModifier {
        let sizeCategory: ContentSizeCategory

        func body(content: Content) -> some View {
            if ProcessInfo.processInfo.arguments.contains("--ui-test-photo-policy-evidence") {
                content.accessibilityValue(
                    sizeCategory == .accessibilityMedium ? "accessibility-medium" : "")
            } else {
                content
            }
        }
    }
#endif

struct PhotoDownloadSection: View {
    @ObservedObject var feed: ChatFeed
    #if DEBUG && IOS_UI_FIXTURES
        @Environment(\.sizeCategory) private var sizeCategory
    #endif
    @State private var mode: ChatPhotoDownload?
    @State private var busy = false
    @State private var failed = false

    var body: some View {
        Section {
            Text("photos.mode").font(.caption).accessibilityIdentifier("photo-download-section")
            if let mode {
                let selection = Binding<ChatPhotoDownload>(
                    get: { mode }, set: { value in save(value) }
                )
                Menu {
                    Picker("photos.mode", selection: selection) {
                        Text(policyLabel(.byNetwork)).tag(ChatPhotoDownload.byNetwork)
                        Text(policyLabel(.always)).tag(ChatPhotoDownload.always)
                        Text(policyLabel(.onTap)).tag(ChatPhotoDownload.onTap)
                    }
                } label: {
                    HStack {
                        Text(policyLabel(mode)).fixedSize(horizontal: false, vertical: true)
                        Spacer(minLength: 8)
                        Image(systemName: "chevron.up.chevron.down").accessibilityHidden(true)
                    }
                }
                .disabled(busy)
                .accessibilityIdentifier("photo-download-policy")
                #if DEBUG && IOS_UI_FIXTURES
                    .modifier(PhotoPolicyEvidence(sizeCategory: sizeCategory))
                #endif
                Text("photos.retention").font(.caption)
            } else if failed {
                Text("profile.photoFailed").font(.caption)
                Button("search.retry") { Task { await load() } }.disabled(busy)
            } else {
                ProgressView("settings.loading").accessibilityIdentifier("photo-download-loading")
            }
        }
        .task(id: feed.owner) { await load() }
    }

    private func load() async {
        (mode, failed) = (nil, false)
        guard let context = feed.context else { return }
        let result = await feed.call(context) { try $0.photoDownload() }
        guard !Task.isCancelled, feed.isCurrent(context) else { return }
        apply(result)
    }

    private func policyLabel(_ mode: ChatPhotoDownload) -> LocalizedStringKey {
        switch mode {
        case .byNetwork: return "photos.byNetwork"
        case .always: return "photos.always"
        case .onTap: return "photos.onTap"
        }
    }

    private func save(_ value: ChatPhotoDownload) {
        guard !busy, let context = feed.context else { return }
        busy = true
        Task {
            let result = await feed.call(context) {
                try $0.setPhotoDownload(mode: value)
                return try $0.photoDownload()
            }
            busy = false
            guard feed.isCurrent(context) else { return }
            apply(result)
            await feed.read()
        }
    }

    private func apply(_ result: Result<ChatPhotoDownload, Error>) {
        switch result {
        case let .success(value):
            mode = value
            failed = false

        case .failure:
            mode = nil
            failed = true
        }
    }
}

@MainActor
struct StickerImportSection: View {
    @ObservedObject var feed: ChatFeed
    @State private var choosing = false
    @State private var importContext: ChatFeed.Context?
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
                importContext = feed.context
                choosing = importContext != nil
            }
            .disabled(working || feed.context == nil)
            .accessibilityIdentifier("sticker-import")
            ForEach(packs, id: \.packId) { pack in
                HStack {
                    if case let .ready(name, _) = pack.state {
                        Text(verbatim: name)
                    } else {
                        Text("chat.loadFailed")
                    }
                    Button("sticker.manager.confirm", role: .destructive) {
                        removing = pack.packId
                        confirmRemoval = true
                    }
                    .disabled(working)
                    .accessibilityIdentifier("sticker-manager-remove")
                }
            }
            if let next {
                Button("search.more") { reload(after: next) }.disabled(working)
            }
            if working { ProgressView() }
            if failed {
                Text("stickers.importFailed")
                Button("search.retry") { reload() }.disabled(working)
            }
            if saved { Image(systemName: "checkmark").accessibilityLabel(Text("stickers.import")) }
        }
        .fileImporter(
            isPresented: $choosing,
            allowedContentTypes: [UTType(filenameExtension: "tar") ?? .archive]
        ) { result in
            guard let context = importContext, feed.isCurrent(context), !working else { return }
            importContext = nil
            guard case let .success(url) = result else { return }
            failed = false
            saved = false
            working = true
            Task {
                let outcome = await feed.call(context) { chats in
                    let archive = try PhotoPrep.read(url, limit: stickerImportByteLimit())
                    return try chats.importStickerPack(archive: archive)
                }
                guard feed.isCurrent(context) else { working = false; return }
                await refresh()
                working = false
                guard feed.isCurrent(context) else { return }
                if case .success = outcome { saved = true } else { failed = true }
            }
        }
        .task(id: feed.owner) { await refresh() }
        .confirmationDialog("sticker.manager.confirm", isPresented: $confirmRemoval) {
            Button("sticker.manager.confirm", role: .destructive) { remove() }
            Button("search.cancel", role: .cancel) { removing = nil }
        }
        .onChange(of: feed.owner) { _ in
            packs = []
            next = nil
            removing = nil
            confirmRemoval = false
            choosing = false
            importContext = nil
            saved = false
            failed = false
        }
    }

    private func reload(after: Data? = nil) {
        guard !working else { return }
        working = true
        Task {
            await refresh(after: after)
            working = false
        }
    }

    private func refresh(after: Data? = nil) async {
        guard let context = feed.context else { return }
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

    private func remove() {
        guard !working, let pack = removing, let context = feed.context else { return }
        removing = nil
        working = true
        let identity = context.identity
        Task {
            let result = await IdentityIO.performBlocking {
                Result {
                    let registry = try RustBridge.identityStore().registry
                    let operation = try registry.operation(
                        id: identity.candidate.location.marker, expectedPeer: identity.peerId)
                    return try operation.removeSavedStickerPack(packId: pack)
                }
            }
            guard feed.isCurrent(context) else { working = false; return }
            await refresh()
            working = false
            guard feed.isCurrent(context) else { return }
            if case .failure = result { failed = true }
        }
    }
}

@MainActor
struct LinkedDevicesSection: View {
    @ObservedObject var feed: ChatFeed
    @State private var rows: [MobileOwnDevice] = []
    @State private var revoking: (key: Data, context: ChatFeed.Context)?
    @State private var confirming = false
    @State private var busy = false
    @State private var failed = false

    var body: some View {
        Section("devices.title") {
            ForEach(rows, id: \.key) { device in
                Text(verbatim: device.key.prefix(3).map { String(format: "%02x", $0) }.joined())
                    .accessibilityIdentifier(device.current ? "device-current" : "device-other")
                if !device.current {
                    Button("devices.disconnect", role: .destructive) {
                        guard let context = feed.context else { return }
                        revoking = (device.key, context)
                        confirming = true
                    }
                    .disabled(busy)
                }
            }
            if busy { ProgressView() }
            if failed { Text("devices.uncertain").font(.caption) }
            Button("devices.refresh") { refresh() }
                .disabled(busy || feed.context == nil)
        }
        .confirmationDialog("devices.disconnect", isPresented: $confirming) {
            Button("devices.disconnect", role: .destructive, action: revoke)
            Button("search.cancel", role: .cancel) { revoking = nil }
        } message: {
            Text("disconnect.text")
        }
        .task(id: feed.owner) {
            rows = []
            revoking = nil
            confirming = false
            busy = false
            failed = false
            refresh()
        }
    }
}

extension LinkedDevicesSection {
    nonisolated private static func directory(_ identity: ChatIdentity) throws
        -> MobileDeviceDirectory
    {
        let location = identity.candidate.location
        return try MobileDeviceDirectory(
            registry: RustBridge.identityStore().registry, id: location.marker,
            expectedPeer: identity.peerId,
            store: RustBridge.keyStore(for: location).requiringExistingKey())
    }


    private func refresh() {
        guard !busy, let context = feed.context else { return }
        busy = true
        Task {
            await load(context)
            if feed.isCurrent(context) { busy = false }
        }
    }

    private func revoke() {
        guard !busy, let (key, context) = revoking, feed.isCurrent(context) else { return }
        revoking = nil
        busy = true
        let identity = context.identity
        Task {
            let result = await IdentityIO.performBlocking {
                Result { try Self.directory(identity).revoke(deviceKey: key) }
            }
            if feed.isCurrent(context) {
                await load(context)
                guard feed.isCurrent(context) else { return }
                if case .failure = result { failed = true }
                busy = false
            }
        }
    }


    private func load(_ context: ChatFeed.Context) async {
        guard feed.isCurrent(context) else { return }
        failed = false
        let identity = context.identity
        let result = await IdentityIO.performBlocking {
            Result {
                try Self.directory(identity).snapshot(live: true)
            }
        }
        guard !Task.isCancelled, feed.isCurrent(context) else { return }
        switch result {
        case let .success(snapshot):
            rows = snapshot.devices
            failed = snapshot.state != .verified

        case .failure:
            failed = true
        }
    }
}

/// The people this identity blocked, then those it passed on.
struct PeopleSections: View {
    @ObservedObject var feed: ChatFeed

    var body: some View {
        PeopleSection(
            feed: feed, tag: "blocked", undoTag: "unblock", title: "settings.blocked",
            hint: "settings.blockedHint",
            none: "settings.blockedNone", failure: "settings.blockedFailed",
            undo: "settings.unblock",
            canRetry: true, list: { try $0.blockedPeers() }, change: { try $0.unblock(peerId: $1) }
        )
        PeopleSection(
            feed: feed, tag: "passed", undoTag: "unpass", title: "settings.passed",
            hint: "settings.passedHint",
            none: "settings.passedNone", failure: "settings.passedFailed", undo: "settings.unpass",
            canRetry: false, list: { try $0.passedPeers() },
            change: { _ = try $0.setPassed(peerId: $1, passed: false) }
        )
    }
}

/// One list of people with an undo on each row. A failure keeps the last rows and says so.
private struct PeopleSection: View {
    @ObservedObject var feed: ChatFeed
    let tag: String
    let undoTag: String
    let title: LocalizedStringKey
    let hint: LocalizedStringKey
    let none: LocalizedStringKey
    let failure: LocalizedStringKey
    let undo: LocalizedStringKey
    let canRetry: Bool
    let list: @Sendable (ChatSession) throws -> [String]
    let change: @Sendable (ChatSession, String) throws -> Void
    @State private var peers: [String]?
    @State private var busy = false
    @State private var failed = false
    @State private var status: ChatStatus?

    var body: some View {
        Section {
            Text(hint).font(.caption).task(id: feed.me) { await refresh(undoing: nil) }
            if peers?.isEmpty == true {
                Text(none).accessibilityIdentifier("\(tag)-none")
            }
            ForEach(Array((peers ?? []).enumerated()), id: \.element) { index, peer in
                row(peer, number: index + 1)
            }
            if failed {
                Text(failure).font(.caption).accessibilityIdentifier("\(tag)-error")
            }
            if let status {
                Group {
                    Text(LocalizedStringKey(status.key))
                    if let details = status.details {
                        Text(verbatim: details).textSelection(.enabled)
                    }
                }
                .font(.caption)
                .accessibilityIdentifier("\(tag)-revoke-status")
            }
        } header: {
            Text(title)
        }
    }

    private func row(_ peer: String, number: Int) -> some View {
        VStack(alignment: .leading) {
            Text(verbatim: contactLabel(peer, feed.names[peer]))
            HStack {
                Button(undo) { Task { await refresh(undoing: peer) } }
                    .accessibilityIdentifier("\(undoTag)-\(number)")
                if canRetry {
                    Button("settings.blockedRetry") { Task { await retry(peer) } }
                        .accessibilityIdentifier("retry-revocation-\(number)")
                }
            }
            // An iOS form row fires every default-styled button in it on any tap.
            .buttonStyle(.borderless)
            .disabled(busy)
        }
    }

    /// The change and the new list run together, as the rows then match what was stored.
    private func refresh(undoing peer: String?) async {
        guard feed.me != nil else { return }
        busy = true
        let (list, change) = (list, change)
        let result = await feed.call { session -> [String] in
            if let peer { try change(session, peer) }
            return try list(session)
        }
        busy = false
        guard case let .success(read) = result else {
            failed = true
            return
        }
        peers = read
        failed = false
        if peer != nil { await feed.read() }
        await feed.loadNames(read)
    }

    /// Blocking again asks the network to revoke the tokens once more.
    private func retry(_ peer: String) async {
        busy = true
        let result = await feed.call { try $0.block(peerId: peer) }
        busy = false
        switch result {
        case let .success(block):
            status = ChatStatus(
                key: block.revocationKey, details: block.revocation == .pending ? block.detail : nil
            )

        case let .failure(error):
            status = ChatStatus(
                key: "settings.blockedRetryFailed", details: String(describing: error))
        }
    }
}
