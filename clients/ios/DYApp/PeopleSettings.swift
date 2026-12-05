import SwiftUI
import UniformTypeIdentifiers

/// Reads and writes preferences for the current identity.
struct PrivacyToggleSection: View {
    @ObservedObject var feed: ChatFeed
    var preference = ChatPrivacyPreference.receipts
    @State private var enabled: Bool?
    @State private var busy = false
    @State private var failed = false

    var body: some View {
        Section {
            Toggle(
                LocalizedStringKey(preference.title),
                isOn: Binding(get: { enabled ?? false }, set: { save($0) })
            )
            .disabled(enabled == nil || busy)
            .accessibilityIdentifier(preference.identifier)
            .task(id: feed.owner) { await load() }
            if let hint = preference.hint {
                Text(LocalizedStringKey(hint)).font(.caption)
            }
            if failed {
                Text(LocalizedStringKey(preference.failure))
                    .font(.caption)
                    .accessibilityIdentifier(preference.errorIdentifier)
                if preference == .typing {
                    Button("privacy.preference.retry") { Task { await load() } }
                }
            }
        }
    }

    private func load() async {
        enabled = nil
        busy = false
        failed = false
        guard let context = feed.context else { return }
        let preference = preference
        let result = await feed.call(context) { try preference.read($0) }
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
        let preference = preference
        Task {
            let result = await feed.call(context) { try preference.write(value, to: $0) }
            guard feed.isCurrent(context) else { return }
            switch result {
            case .success:
                enabled = value
                failed = false

            case .failure:
                if preference == .typing { enabled = nil }
                failed = true
            }
            busy = false
        }
    }
}

@MainActor
struct PresenceAudienceSection: View {
    @ObservedObject var feed: ChatFeed
    @State private var enabled: Bool?
    @State private var busy = true

    var body: some View {
        Section {
            if let enabled {
                Picker("presence.title", selection: Binding(get: { enabled }, set: { save($0) })) {
                    Text("presence.matches").tag(true)
                    Text("presence.nobody").tag(false)
                }
                .pickerStyle(.menu)
                .disabled(busy)
                .accessibilityValue(Text(enabled ? "presence.matches" : "presence.nobody"))
                .accessibilityIdentifier("presence-audience")
            } else if busy {
                ProgressView()
            } else {
                Text("presence.failed").font(.caption)
                Button("presence.retry") { Task { await load() } }
            }
            Text("presence.hint").font(.caption)
        }
        .task { await load() }
    }

    private func load() async {
        guard let context = feed.context else {
            busy = false
            return
        }
        busy = true
        let result = await feed.call(context) { try $0.presenceEnabled() }
        guard !Task.isCancelled, feed.isCurrent(context) else { return }
        enabled = try? result.get()
        busy = false
    }

    private func save(_ value: Bool) {
        guard !busy, enabled != nil, let context = feed.context else { return }
        busy = true
        Task {
            let result = await feed.call(context) { try $0.setPresenceEnabled(enabled: value) }
            guard feed.isCurrent(context) else { return }
            enabled = (try? result.get()).map { value }
            busy = false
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
            LocalCollectionView(
                owner: feed.owner, tag: "devices", refreshTitle: "devices.refresh", items: rows,
                entry: {
                    let key = $0.key.map { String(format: "%02x", $0) }.joined()
                    return LocalCollectionEntry(target: key, label: key)
                },
                refresh: refresh, row: deviceRow)
            if busy { ProgressView().accessibilityIdentifier("devices-loading") }
            if failed { Text("devices.uncertain").font(.caption) }
        }
        .confirmationDialog("devices.disconnect", isPresented: $confirming) {
            Button("devices.disconnect", role: .destructive, action: revoke)
                .accessibilityIdentifier("device-disconnect-confirm")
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

    private func deviceRow(_ device: MobileOwnDevice, at _: Int) -> some View {
        Group {
            Text(verbatim: device.key.prefix(3).map { String(format: "%02x", $0) }.joined())
                .accessibilityIdentifier(device.current ? "device-current" : "device-other")
            if !device.current {
                Button("devices.disconnect", role: .destructive) {
                    guard let context = feed.context else { return }
                    revoking = (device.key, context)
                    confirming = true
                }
                .disabled(busy)
                .accessibilityIdentifier("device-disconnect")
            }
        }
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
            LocalCollectionView(
                owner: feed.owner, tag: tag, items: peers,
                entry: {
                    LocalCollectionEntry(
                        target: $0, label: contactLabel($0, feed.names[$0]))
                },
                refresh: { Task { await refresh(undoing: nil) } },
                row: { row($0, number: $1) }
            )
            if failed {
                Text(failure).font(.caption).accessibilityIdentifier("\(tag)-error")
            }
            if let status {
                Group {
                    Text(LocalizedStringKey(status.key))
                    if let details = status.details {
                        DiagnosticDetails(text: details, identifier: "\(tag)-revoke-details")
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
