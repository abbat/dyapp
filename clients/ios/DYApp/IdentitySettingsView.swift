import SwiftUI

/// Inventory and explicit identity actions for the selected Apple key slot.
struct IdentitySettingsView: View {
    @Environment(\.dismiss) private var dismiss
    @Environment(\.sizeCategory) private var contentSize
    let candidate: IdentityCandidate
    let peerId: String
    let feed: ChatFeed?
    @ObservedObject var identities: IdentitySession
    /// Replaces the network link where the start screen owns that navigation.
    var openNetwork: (() -> Void)?
    var category: SettingsCategory?
    @State private var selectedCategory: SettingsCategory?
    @State private var rows: [IdentityInventoryRow] = []
    @State private var isLoading = true
    @State private var readFailed = false
    @State private var isWorking = false
    @State private var authenticatingRemoval = false
    @State private var actionFailed = false
    @State private var showRemoveConfirmation = false
    @State private var showReceivedViews = false
    @State private var showIdentities = false
    @State private var peopleCollection: PeopleCollection?
    /// This identity has published, so removal withdraws its profile first.
    @State private var hasPublished = false
    @State private var removalAllowed: Bool?
    @State private var hasOtherCopy = false
    @State private var withdrawFailed = false
    @State private var withdrawalRevision = 0
    @State private var opening = UUID()

    private var removableSlot: UUID? {
        guard removalAllowed == true, case .slot(let id) = candidate.location
        else {
            return nil
        }
        return id
    }

    @ViewBuilder var body: some View {
        #if os(iOS)
            if category == nil, let selectedCategory {
                settingsDetail(selectedCategory)
                    .id(selectedCategory.id)
                    .navigationBarBackButtonHidden(true)
                    .toolbar {
                        ToolbarItem(placement: .navigationBarLeading) {
                            settingsBack(contentSize: contentSize) { self.selectedCategory = nil }
                        }
                    }
            } else {
                form
            }
        #else
            form
        #endif
    }

    private var form: some View {
        let content = ScrollingForm {
            if category == nil { settingsHub(selection: $selectedCategory) }
            if category == .account {
                #if os(iOS)
                    identitySummary
                #else
                    identityRows
                #endif

                Section {
                    if let openNetwork {
                        Button("network.title", action: openNetwork)
                            .accessibilityIdentifier("settings-network")
                    } else {
                        NavigationLink(
                            destination: NetworkDraftView(candidate: candidate, peerId: peerId)
                        ) {
                            Text("network.title")
                        }
                        .accessibilityIdentifier("settings-network")
                    }
                }
            }

            #if os(macOS)
                if category == .appearance { MenuBarSection() }
                if category == .account { StorageSection(candidate: candidate) }
            #endif

            if let feed {
                switch category {

                case .some(.notifications):
                    MailNoticeSection(feed: feed)

                case .some(.privacy):
                    PrivacyToggleSection(feed: feed, preference: .views)
                    Button("privacy.views.received.title") { showReceivedViews = true }
                        .accessibilityIdentifier("settings-received-views")
                    PrivacyToggleSection(feed: feed)
                    PrivacyToggleSection(feed: feed, preference: .typing).id(feed.owner)
                    PresenceAudienceSection(feed: feed).id(feed.owner)
                    #if os(iOS)
                        PeopleSections(feed: feed) { peopleCollection = $0 }.id(feed.owner)
                    #else
                        PeopleSections(feed: feed).id(feed.owner)
                    #endif
                    PrivacyManualLink()

                case .some(.photos):
                    PhotoDownloadSection(feed: feed)
                    MediaCacheSettings(feed: feed).id(feed.owner)

                case .some(.account):
                    LinkedDevicesSection(feed: feed)
                    LinkApprovalSection(feed: feed)
                    LinkReceiveSection(feed: feed, installed: identities.reloadAfterSlotChange)

                case .some(.about):
                    #if os(iOS)
                        ClientDiagnostics(feed: feed).id(feed.owner)
                    #endif

                default:
                    EmptyView()
                }
            }

            #if os(iOS)
                if category == .appearance { AppearanceSection() }
            #endif
            if category == .about { AboutSettingsSection() }

            #if os(macOS)
                if category == .account { identityActions }
            #endif
        }
        .navigationTitle(category?.title ?? "settings.title")
        .settingsCategoryHeading(category)
        .sheet(item: $peopleCollection) { collection in
            if let feed {
                VStack {
                    Button("view.back") { peopleCollection = nil }
                    PeopleSections(feed: feed).detail(collection)
                }
                .id(feed.owner)
            }
        }
        .sheet(isPresented: $showReceivedViews) {
            if let feed {
                ReceivedViewsScreen(feed: feed).id(feed.owner)
            }
        }
        #if os(iOS)
            .sheet(isPresented: $showIdentities) { identityInventory }
        #endif
        .task {
            if category == .account { await load() }
        }
        .onDisappear {
            guard category == .account else { return }
            opening = UUID()
            isWorking = false
            authenticatingRemoval = false
        }
        #if os(iOS)
            return content
        #else
            return identityRemovalAlert(content)
        #endif
    }

    @ViewBuilder private var identityRows: some View {
        let currentOpening = opening
        Section {
            if isLoading && rows.isEmpty {
                ProgressView("settings.loading")
            } else {
                if readFailed {
                    Text("settings.readFailed").accessibilityIdentifier("settings-error")
                    Button("identity.retry") { Task { await load() } }
                }
                LocalCollectionView(
                    owner: feed?.owner ?? opening, tag: "identity", items: rows,
                    entry: { LocalCollectionEntry(target: $0.id, label: $0.peerID ?? "") },
                    refresh: { Task { await load() } },
                    row: { row, _ in
                        VStack(alignment: .leading) {
                            VStack(alignment: .leading) {
                                if let peerID = row.peerID {
                                    Text(peerID)
                                } else {
                                    Text(row.candidate.state.inventoryLabel)
                                }
                                Text("settings.keychain")
                                if row.candidate.location == candidate.location {
                                    Text("settings.active")
                                }
                            }
                            .accessibilityElement(children: .combine)
                            .accessibilityIdentifier(
                                row.candidate.location == candidate.location
                                    ? "settings-active" : "settings-identity-\(row.id)")
                            if row.peerID != nil
                                && row.candidate.location != candidate.location
                            {
                                Button("settings.select") {
                                    Task {
                                        guard isCurrent(currentOpening) else { return }
                                        await select(row.candidate.location)
                                    }
                                }
                                .disabled(isWorking || identities.busy)
                                .accessibilityIdentifier("settings-select-\(row.id)")
                            }
                        }
                    })
            }
        } header: {
            Text("settings.identities")
                .fixedSize(horizontal: false, vertical: true)
        }
    }

    @ViewBuilder private var identityActions: some View {
        let currentOpening = opening
        Section {
            Text("settings.createWarning")
            Button("settings.create") {
                Task {
                    guard isCurrent(currentOpening) else { return }
                    await create()
                }
            }
            .disabled(isLoading || readFailed || isWorking || identities.busy)
            .accessibilityIdentifier("settings-create")
            if isWorking { ProgressView("settings.working") }
            if actionFailed {
                Text("settings.actionFailed").accessibilityIdentifier(
                    "settings-action-error")
            }
        }

        if !isLoading, !readFailed, removalAllowed == nil, case .slot = candidate.location {
            Section {
                Text("settings.removeReviewFailed")
                    .accessibilityIdentifier("settings-remove-review-failed")
                Button("identity.retry") { Task { await load() } }
                    .disabled(isWorking || identities.busy)
            }
        } else if let id = removableSlot {
            Section {
                if withdrawFailed {
                    removalRecovery(id, opening: currentOpening)
                } else {
                    Button("settings.remove", role: .destructive) {
                        guard isCurrent(currentOpening) else { return }
                        showRemoveConfirmation = true
                    }
                    .disabled(isLoading || readFailed || isWorking || identities.busy)
                    .accessibilityIdentifier("settings-remove")
                }
            }
        }
    }

    #if os(iOS)
        private var identityInventory: some View {
            SettingsCollectionSheet(
                title: contentSize.isAccessibilityCategory ? "" : "settings.identities",
                backIdentifier: "settings-identities-back",
                isPresented: $showIdentities, busy: isWorking || identities.busy
            ) {
                identityRemovalAlert(
                    ScrollingForm {
                        identityRows
                        identityActions
                    })
            }
        }

        private var identitySummary: some View {
            Button {
                showIdentities = true
            } label: {
                SettingsCollectionLabel(
                    title: "settings.identities",
                    count: isLoading || readFailed ? nil : rows.count)
            }
            .accessibilityIdentifier("settings-identities")
            .accessibilityValue(isLoading || readFailed ? "" : rows.count.formatted())
        }
    #endif

    private func identityRemovalAlert(_ content: some View) -> some View {
        let currentOpening = opening
        // Keep the presenter outside the conditional, scrolling Form section.
        return
            content
            .alert(
                "settings.removeTitle", isPresented: $showRemoveConfirmation,
                presenting: removableSlot
            ) { id in
                Button("settings.removeCancel", role: .cancel) {}
                Button("settings.removeConfirm", role: .destructive) {
                    Task {
                        guard await authenticateRemoval(currentOpening) else { return }
                        await withdrawThenRemove(id)
                    }
                }
            } message: { _ in
                removalMessage
            }
    }
}

extension IdentitySettingsView {
    private var removalWarning: LocalizedStringKey {
        hasOtherCopy ? "settings.removeWarning" : "settings.removeLastWarning"
    }

    private var removalMessage: Text {
        let warning =
            Text(peerId) + Text(verbatim: "\n") + Text(removalWarning)
            + Text(verbatim: "\n") + Text("settings.removeData")
        guard hasPublished else { return warning }
        let next: LocalizedStringKey =
            withdrawFailed ? "settings.removeOffline" : "settings.removeWithdraws"
        return warning + Text(verbatim: "\n") + Text(next)
    }

    private func removalRecovery(_ id: UUID, opening currentOpening: UUID) -> some View {
        VStack(alignment: .leading) {
            removalMessage.accessibilityIdentifier("settings-remove-offline")
                .accessibilityValue(String(withdrawalRevision))
            Button("settings.removeCancel") {
                guard isCurrent(currentOpening) else { return }
                withdrawFailed = false
            }
            .accessibilityIdentifier("settings-remove-cancel-offline")
            Button("identity.retry") {
                Task {
                    guard await authenticateRemoval(currentOpening) else { return }
                    await withdrawThenRemove(id)
                }
            }
            .accessibilityIdentifier("settings-remove-retry")
            #if os(iOS) && DEBUG && IOS_UI_FIXTURES
                .modifier(SettingsTextSizeEvidence())
            #endif
            Button("settings.removeAnyway", role: .destructive) {
                Task {
                    guard await authenticateRemoval(currentOpening) else { return }
                    await remove(id)
                }
            }
            .accessibilityIdentifier("settings-remove-anyway")
        }
        // These controls share one Form row; automatic style can activate every button in it.
        .buttonStyle(.borderless)
        .disabled(isWorking || identities.busy || authenticatingRemoval)
    }

    @MainActor
    private func load() async {
        isLoading = true
        readFailed = false
        removalAllowed = nil
        let (current, currentPeerID) = (candidate, peerId)
        let currentOpening = opening
        let result = await IdentityIO.performBlocking { () -> InventoryLoad in
            do {
                let items = try RustBridge.identityInventory()
                let review = try? RustBridge.identityStore().removalReview(
                    current.location, peerId: currentPeerID)
                // Unknown publication state must never authorize skipping withdrawal.
                guard let review,
                    let visibility = try? RustBridge.visibility(for: current, peerId: currentPeerID)
                else {
                    return .loaded(items, published: false, allowed: nil, otherCopy: false)
                }
                return .loaded(
                    items, published: visibility.version > 0,
                    allowed: review.allowed, otherCopy: review.hasOtherCopy)
            } catch { return .failed }
        }
        guard !Task.isCancelled, isCurrent(currentOpening) else { return }
        switch result {
        case let .loaded(items, published, allowed, otherCopy):
            rows = items
            hasPublished = published
            removalAllowed = allowed
            hasOtherCopy = otherCopy

        case .failed:
            readFailed = true
        }
        isLoading = false
    }

    @MainActor
    private func authenticateRemoval(_ expectedOpening: UUID) async -> Bool {
        guard !authenticatingRemoval, !isWorking, isCurrent(expectedOpening) else { return false }
        authenticatingRemoval = true
        let passed = await DeviceOwnerAuthentication.check()
        authenticatingRemoval = false
        return passed && isCurrent(expectedOpening)
    }

    private func isCurrent(_ expectedOpening: UUID) -> Bool {
        opening == expectedOpening && identities.resolution == .ready(candidate, peerId)
    }

    @MainActor
    private func create() async {
        guard !isWorking else { return }
        isWorking = true
        actionFailed = false
        let currentOpening = opening
        let succeeded = await identities.perform { try RustBridge.createIdentity() }
        guard !Task.isCancelled, opening == currentOpening else { return }
        finish(succeeded)
    }

    @MainActor
    private func select(_ location: IdentityLocation) async {
        guard !isWorking else { return }
        isWorking = true
        actionFailed = false
        let currentOpening = opening
        let succeeded = await identities.perform { try RustBridge.selectIdentity(location) }
        guard !Task.isCancelled, opening == currentOpening else { return }
        finish(succeeded)
    }

    /// The tombstone goes first; when no node takes it, the person chooses to wait or remove anyway.
    @MainActor
    private func withdrawThenRemove(_ id: UUID) async {
        guard hasPublished else {
            await remove(id)
            return
        }
        guard !isWorking else { return }
        isWorking = true
        actionFailed = false
        let (current, currentPeerID) = (candidate, peerId)
        let currentOpening = opening
        let withdrawn = await IdentityIO.performBlocking {
            (try? RustBridge.withdrawProfile(for: current, peerId: currentPeerID)) != nil
        }
        guard !Task.isCancelled, isCurrent(currentOpening) else { return }
        isWorking = false
        withdrawalRevision += 1
        if withdrawn {
            await remove(id)
        } else {
            // Inline recovery survives even an immediate failure while the alert is dismissing.
            withdrawFailed = true
        }
    }

    @MainActor
    private func remove(_ id: UUID) async {
        guard !isWorking else { return }
        isWorking = true
        actionFailed = false
        let confirmedPeerID = peerId
        let currentOpening = opening
        let succeeded = await identities.perform {
            try RustBridge.removeIdentity(id, confirming: confirmedPeerID)
        }
        guard !Task.isCancelled, opening == currentOpening else { return }
        isWorking = false
        if succeeded || identities.resolution != .ready(candidate, peerId) {
            close()
        } else {
            actionFailed = true
            await load()
        }
    }

    @MainActor
    private func finish(_ succeeded: Bool) {
        isWorking = false
        if succeeded {
            close()
        } else {
            actionFailed = true
        }
    }

    /// On macOS these settings fill the detail column, where dismiss closes the whole window;
    /// the identity change clears the selection that shows this detail instead.
    private func close() {
        #if os(iOS)
            showIdentities = false
            dismiss()
        #endif
    }
}
