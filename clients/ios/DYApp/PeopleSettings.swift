import SwiftUI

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
                Text("presence.title").accessibilityAddTraits(.isHeader)
                audienceOption("presence.matches", value: true, selected: enabled)
                audienceOption("presence.nobody", value: false, selected: !enabled)
            } else if busy {
                ProgressView()
            } else {
                Text("presence.failed").font(.caption)
                Button("presence.retry") { Task { await load() } }
            }
            Text("presence.hint").font(.caption).accessibilityIdentifier("presence-hint")
        }
        .task { await load() }
    }

    private func audienceOption(
        _ title: LocalizedStringKey, value: Bool, selected: Bool
    ) -> some View {
        Button {
            if !selected { save(value) }
        } label: {
            Label(title, systemImage: selected ? "largecircle.fill.circle" : "circle")
                .labelStyle(.titleAndIcon)
                .accessibilityLabel(Text(title))
        }
        .disabled(busy)
        .accessibilityAddTraits(selected ? .isSelected : [])
        .accessibilityIdentifier(value ? "presence-matches" : "presence-nobody")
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
struct LinkedDevicesSection: View {
    @ObservedObject var feed: ChatFeed
    @State private var rows: [MobileOwnDevice]?
    @State private var showDevices = false
    @State private var revoking: (key: Data, context: ChatFeed.Context)?
    @State private var confirming = false
    @State private var busy = false
    @State private var failure: LocalizedStringKey?

    var body: some View {
        Group {
            #if os(iOS)
                Button {
                    showDevices = true
                } label: {
                    SettingsCollectionLabel(title: "devices.title", count: rows?.count)
                }
                .accessibilityIdentifier("settings-devices")
                .accessibilityValue(rows?.count.formatted() ?? "")
                .sheet(isPresented: $showDevices) {
                    SettingsCollectionSheet(
                        title: "devices.title", backIdentifier: "settings-devices-back",
                        isPresented: $showDevices
                    ) {
                        ScrollingForm { deviceList }
                    }
                }
            #else
                deviceList
            #endif
        }
        .task(id: feed.owner) {
            rows = nil
            revoking = nil
            confirming = false
            busy = false
            failure = nil
            refresh()
        }
    }

    private var deviceList: some View {
        Section("devices.title") {
            LocalCollectionView(
                owner: feed.owner, tag: "devices", refreshTitle: "devices.refresh", items: rows,
                entry: {
                    let key = $0.key.map { String(format: "%02x", $0) }.joined()
                    return LocalCollectionEntry(target: key, label: key)
                },
                refresh: refresh, row: deviceRow)
            if busy { ProgressView().accessibilityIdentifier("devices-loading") }
            if let failure {
                Text(failure).font(.caption)
            } else if !busy && rows?.isEmpty == true {
                Text("devices.empty").font(.caption)
            }
        }
        .confirmationDialog("devices.disconnect", isPresented: $confirming) {
            Button("devices.disconnect", role: .destructive, action: revoke)
                .accessibilityIdentifier("device-disconnect-confirm")
            Button("search.cancel", role: .cancel) { revoking = nil }
        } message: {
            Text("disconnect.text")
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
        busy = true
        let identity = context.identity
        Task {
            let passed = await DeviceOwnerAuthentication.check()
            guard feed.isCurrent(context), revoking?.key == key else {
                busy = false
                return
            }
            guard passed else {
                busy = false
                confirming = true
                return
            }
            revoking = nil
            let result = await IdentityIO.performBlocking {
                Result { try Self.directory(identity).revoke(deviceKey: key) }
            }
            if feed.isCurrent(context) {
                await load(context)
                guard feed.isCurrent(context) else { return }
                if case .failure = result { failure = "devices.uncertain" }
                busy = false
            }
        }
    }


    private func load(_ context: ChatFeed.Context) async {
        guard feed.isCurrent(context) else { return }
        failure = nil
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
            if snapshot.state != .verified { failure = "devices.readFailed" }

        case .failure:
            failure = "devices.readFailed"
        }
    }
}

/// One list of people with an undo on each row. A failure keeps the last rows and says so.
struct PeopleSection: View {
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
    var linked = false
    var open: (() -> Void)?
    @State private var peers: [String]?
    @State private var busy = false
    @State private var failed = false
    @State private var status: ChatStatus?
    #if DEBUG && IOS_UI_FIXTURES
        @State private var failNextRefresh = false
    #endif

    var body: some View {
        if linked {
            Section {
                if let open {
                    Button(action: open) { summary }
                        .accessibilityIdentifier("settings-\(tag)")
                } else {
                    NavigationLink(destination: ScrollingForm { detail }.navigationTitle(title)) {
                        summary
                    }
                    .accessibilityIdentifier("settings-\(tag)")
                }
            }
            .task(id: feed.owner) { await load() }
            if failed { Text(failure).font(.caption) }
        } else {
            Section {
                Text(hint).font(.caption).task(id: feed.owner) { await load() }
                if peers?.isEmpty == true {
                    Text(none).accessibilityIdentifier("\(tag)-none")
                }
                LocalCollectionView(
                    owner: feed.owner, tag: tag, items: peers,
                    entry: {
                        LocalCollectionEntry(
                            target: $0, label: contactLabel($0, feed.names[$0]))
                    },
                    refresh: { beginRefresh() },
                    row: { row($0, number: $1) }
                )
                #if DEBUG && IOS_UI_FIXTURES
                    if ProcessInfo.processInfo.arguments.contains("--ui-test-contact-lists") {
                        Button("Seed contact list fixture") { beginFixture() }
                            .accessibilityIdentifier("\(tag)-fixture-seed")
                            .disabled(busy)
                    }
                #endif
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
    }

    private var summary: some View {
        HStack {
            Text(title)
            Spacer()
            if let peers {
                Text(verbatim: String(peers.count))
            } else {
                ProgressView()
            }
        }
        .contentShape(Rectangle())
    }

    private var detail: Self {
        Self(
            feed: feed, tag: tag, undoTag: undoTag, title: title, hint: hint, none: none,
            failure: failure, undo: undo, canRetry: canRetry, list: list, change: change)
    }

    private func row(_ peer: String, number: Int) -> some View {
        VStack(alignment: .leading) {
            Text(verbatim: contactLabel(peer, feed.names[peer]))
            HStack {
                Button(undo) { beginRefresh(undoing: peer) }
                    .accessibilityIdentifier("\(undoTag)-\(number)")
                if canRetry {
                    Button("settings.blockedRetry") {
                        guard let context = feed.context else { return }
                        Task { await retry(peer, in: context) }
                    }
                    .accessibilityIdentifier("retry-revocation-\(number)")
                }
            }
            // An iOS form row fires every default-styled button in it on any tap.
            .buttonStyle(.borderless)
            .disabled(busy)
        }
    }

    private func load() async {
        guard let context = feed.context else { return }
        await refresh(undoing: nil, in: context)
    }

    private func beginRefresh(undoing peer: String? = nil) {
        guard let context = feed.context, !busy else { return }
        Task { await refresh(undoing: peer, in: context, explicit: true) }
    }

    #if DEBUG && IOS_UI_FIXTURES
        private func beginFixture() {
            guard let context = feed.context, !busy else { return }
            let blocked = tag == "blocked"
            busy = true
            Task {
                let result = await feed.call(context) { session in
                    for digit in (blocked ? ["a", "b"] : ["c", "d"]) {
                        let peer = String(repeating: digit, count: 64)
                        if blocked {
                            _ = try session.block(peerId: peer)
                        } else {
                            _ = try session.setPassed(peerId: peer, passed: true)
                        }
                    }
                    return true
                }
                guard feed.isCurrent(context) else { return }
                guard case .success = result else {
                    busy = false
                    failed = true
                    return
                }
                failNextRefresh = blocked
                await refresh(undoing: nil, in: context)
            }
        }
    #endif

    /// The change and the new list run together, as the rows then match what was stored.
    private func refresh(
        undoing peer: String?, in context: ChatFeed.Context, explicit: Bool = false
    ) async {
        guard !Task.isCancelled, feed.isCurrent(context) else { return }
        busy = true
        #if DEBUG && IOS_UI_FIXTURES
            let failRead = explicit && peer == nil && failNextRefresh
            if failRead { failNextRefresh = false }
        #endif
        let (list, change) = (list, change)
        let result = await feed.call(context) { session -> [String] in
            #if DEBUG && IOS_UI_FIXTURES
                if failRead { throw CocoaError(.fileReadUnknown) }
            #endif
            if let peer { try change(session, peer) }
            return try list(session)
        }
        guard !Task.isCancelled, feed.isCurrent(context) else { return }
        busy = false
        guard case let .success(read) = result else {
            failed = true
            return
        }
        peers = read
        failed = false
        if peer != nil { await feed.read() }
        guard !Task.isCancelled, feed.isCurrent(context) else { return }
        await feed.loadNames(read)
    }

    /// Blocking again asks the network to revoke the tokens once more.
    private func retry(_ peer: String, in context: ChatFeed.Context) async {
        guard !Task.isCancelled, feed.isCurrent(context) else { return }
        busy = true
        let result = await feed.call(context) { try $0.block(peerId: peer) }
        guard !Task.isCancelled, feed.isCurrent(context) else { return }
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
