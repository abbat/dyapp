import SwiftUI

/// Verified sample search over the active network: the nodes pick the sample, filters appear for the
/// fields they offer, and only profiles the shared core verified are listed.
struct SearchView: View {
    @ObservedObject var session: SearchSession
    let candidate: IdentityCandidate
    let peerId: String
    @ObservedObject var feed: ChatFeed
    /// Replaces the network link where the start screen owns that navigation.
    var openNetwork: (() -> Void)?
    @State private var opened: OpenedProfile?
    @State private var chat: OpenedProfile?

    var body: some View {
        let owner = session.context(for: candidate, peerId: peerId)
        Group {
            if owner == nil {
                ProgressView("search.loading").accessibilityIdentifier("search-preparing")
            } else if let opened {
                FoundProfileView(
                    peer: opened.peer, known: opened.known, feed: feed,
                    back: { self.opened = nil },
                    message: {
                        chat = opened
                        self.opened = nil
                    },
                    openChat: {
                        chat = OpenedProfile(peer: $0, known: nil)
                        self.opened = nil
                    },
                    blocked: {
                        chat = nil
                        self.opened = nil
                    }
                )
                .id([feed.owner.uuidString, opened.peer])
            } else if let chat {
                ChatView(
                    feed: feed, peer: chat.peer,
                    profile: { opened = chat },
                    openProfile: { opened = OpenedProfile(peer: $0, known: nil) },
                    back: { self.chat = nil },
                    blocked: { self.chat = nil }
                )
                .id([feed.owner.uuidString, chat.peer])
            } else {
                ScrollingForm {
                    SavedProfilesBlock(feed: feed) { peer in
                        guard session.context(for: candidate, peerId: peerId) == owner else {
                            return
                        }
                        opened = OpenedProfile(peer: peer, known: nil)
                    }
                    .id(feed.owner)
                    Text("search.sample").font(.caption)
                    SearchFilterFields(inputs: $session.filters)
                    Button("search.run") {
                        if let owner { session.run(owner: owner) }
                    }
                    .disabled(session.state.isLoading)
                    .fixedSize(horizontal: false, vertical: true)
                    .accessibilityIdentifier("run-search")
                    #if os(iOS) && DEBUG && IOS_UI_FIXTURES
                        .modifier(SearchTextSizeEvidence())
                    #endif
                    status
                    #if DEBUG
                        if session.heldUITestRun != nil, !session.state.isLoading {
                            Button("Release held search") { session.releaseUITestRun() }
                                .accessibilityIdentifier("search-release-fixture")
                        }
                    #endif
                }
            }
        }
        .navigationTitle("search.title")
        .task(id: candidate.location.marker + ":" + peerId) {
            guard !Task.isCancelled else { return }
            opened = nil
            chat = nil
            session.open(candidate, peerId: peerId)
        }
    }

    @ViewBuilder private var status: some View {
        let owner = session.context(for: candidate, peerId: peerId)
        switch session.state {
        case .idle:
            Text("search.idle").font(.caption).accessibilityIdentifier("search-status")

        case .loading:
            Text("search.loading").font(.caption).accessibilityIdentifier("search-status")
            Button("search.cancel") {
                if let owner { session.cancel(owner: owner) }
            }
            .accessibilityIdentifier("search-cancel")

        case let .failed(key, details):
            Text(LocalizedStringKey(key)).accessibilityIdentifier("search-status")
            if !details.isEmpty {
                DiagnosticDetails(text: details, identifier: "search-failures")
            }
            if !searchFixTheFields.contains(key) {
                if let openNetwork {
                    Button("search.openNetwork", action: openNetwork)
                        .accessibilityIdentifier("search-open-network")
                } else {
                    NavigationLink(
                        destination: NetworkDraftView(candidate: candidate, peerId: peerId)
                    ) {
                        Text("search.openNetwork")
                    }
                    .accessibilityIdentifier("search-open-network")
                }
                Button("search.retry") {
                    if let owner { session.run(owner: owner) }
                }
                .accessibilityIdentifier("search-retry")
            }

        case let .done(result):
            SearchResults(
                result: result, photos: feed.photos,
                open: { opened = OpenedProfile(peer: $0.peerId, known: $0) },
                again: { if let owner { session.run(owner: owner) } }
            )
            if session.hasMore, let owner {
                Button("search.nextPage") { session.loadMore(owner: owner) }
                    .accessibilityIdentifier("search-more-results")
            }
        }
    }
}

/// Typed failures with each verified profile; an empty sample points at the filters instead of
/// offering another one.
private struct SearchResults: View {
    let result: ProfileSearchResult
    let photos: PeerPhotos
    let open: (FoundProfile) -> Void
    let again: () -> Void

    private var mainPhotos: [Data] { result.profiles.compactMap { $0.photos.first } }

    var body: some View {
        Text(verbatim: searchCountText(result))
            .accessibilityIdentifier("search-status")
            .task(id: mainPhotos) { await photos.fetch(mainPhotos, full: false) }
        if result.profiles.isEmpty, !result.isIncomplete {
            Text("search.emptyText").font(.caption)
        }
        ForEach(Array(result.failures.enumerated()), id: \.offset) { _, failure in
            Text(verbatim: searchFailureText(failure)).font(.caption)
                .accessibilityIdentifier("search-failures")
        }
        ForEach(Array(result.profiles.enumerated()), id: \.offset) { index, found in
            Button {
                open(found)
            } label: {
                SearchResultRow(found: found, photos: photos)
            }
            .buttonStyle(.plain)
            .accessibilityIdentifier("result-\(index + 1)")
            #if os(iOS) && DEBUG && IOS_UI_FIXTURES
                .modifier(SearchTextSizeEvidence())
            #endif
        }
        if !result.profiles.isEmpty || result.isIncomplete {
            Button("search.again", action: again)
                .accessibilityIdentifier("search-again")
        }
    }
}

#if os(iOS) && DEBUG && IOS_UI_FIXTURES
    private struct SearchTextSizeEvidence: ViewModifier {
        @Environment(\.sizeCategory) private var sizeCategory

        func body(content: Content) -> some View {
            if ProcessInfo.processInfo.arguments.contains("--ui-test-search-evidence") {
                content.accessibilityValue(
                    sizeCategory == .accessibilityMedium ? "accessibility-medium" : "")
            } else {
                content
            }
        }
    }
#endif

/// One verified profile: the main photo, the short Peer ID, its possible age and country.
struct SearchResultRow: View {
    let found: FoundProfile
    let photos: PeerPhotos

    private var summary: String {
        let draft = ProfileRustDraftStore.values(from: found.draft)
        var parts: [String] = []
        // A profile this client cannot project still lists, under its Peer ID alone.
        if let preview = try? ProfilePublicPreview(draft: draft.values, country: draft.country),
            let youngest = preview.youngest, let oldest = preview.oldest
        {
            parts.append(youngest == oldest ? String(youngest) : "\(youngest)-\(oldest)")
        }
        if !draft.country.isEmpty { parts.append(countryName(draft.country)) }
        return parts.isEmpty
            ? NSLocalizedString("profile.noPublicFields", comment: "")
            : parts.joined(separator: ", ")
    }

    var body: some View {
        HStack {
            PeerAvatar(photos: photos, peer: found.peerId, hash: found.photos.first)
            VStack(alignment: .leading) {
                Text(verbatim: "@\(found.peerId.suffix(6))").font(.headline)
                Text(verbatim: summary).font(.caption)
            }
            // A plain button takes taps only on its content, and the row looks tappable to its edge.
            Spacer(minLength: 0)
        }
        .contentShape(Rectangle())
    }
}

/// A rate limit names the wait in whole seconds, rounded up.
func searchFailureText(_ failure: ProfileSearchFailure) -> String {
    switch failure {
    case .noNodes:
        return NSLocalizedString("search.failureNoNodes", comment: "")

    case .unavailable:
        return NSLocalizedString("search.failureUnavailable", comment: "")

    case .timeout:
        return NSLocalizedString("search.failureTimeout", comment: "")

    case let .rateLimited(retryAfterMs):
        return String(
            format: NSLocalizedString("search.failureRateLimited", comment: ""),
            String((retryAfterMs + 999) / 1_000))

    case .puzzle:
        return NSLocalizedString("search.failurePuzzle", comment: "")

    case .invalid:
        return NSLocalizedString("search.failureInvalid", comment: "")
    }
}

/// Filters the last sample offered, the optional scales behind a switch, and the local employer filter.
private struct SearchFilterFields: View {
    @Environment(\.sizeCategory) private var sizeCategory
    @Binding var inputs: SearchFilterInputs
    @FocusState private var editingCompany: Bool

    var body: some View {
        if inputs.ageOffered {
            TextField("search.ageMin", text: $inputs.ageMin).accessibilityIdentifier(
                "search-age-min")
            TextField("search.ageMax", text: $inputs.ageMax).accessibilityIdentifier(
                "search-age-max")
        }
        if inputs.heightOffered {
            TextField("search.heightMin", text: $inputs.heightMin).accessibilityIdentifier(
                "search-height-min")
            TextField("search.heightMax", text: $inputs.heightMax).accessibilityIdentifier(
                "search-height-max")
        }
        if inputs.countryOffered {
            PlacePicker(
                country: $inputs.country, place: $inputs.place, text: $inputs.placeText,
                disabled: false,
                idPrefix: "search", anyLabel: "search.any", placeShown: inputs.placeOffered)
        }
        if inputs.interestOffered {
            TextField("search.interest", text: $inputs.interest)
                .accessibilityIdentifier("search-interest")
        }
        if inputs.mutualOffered {
            Toggle("search.mutual", isOn: $inputs.mutual).accessibilityIdentifier("search-mutual")
            Text("search.mutualHint").font(.caption)
        }
        if !inputs.shownScales.isEmpty {
            // A value picked earlier still applies while the switch is off.
            Toggle("search.more", isOn: $inputs.moreOpen).accessibilityIdentifier("search-more")
            if inputs.moreOpen { scales }
        }
        if sizeCategory.isAccessibilityCategory {
            VStack(alignment: .leading) {
                Text("search.employer").accessibilityHidden(true)
                employerPicker
                    .pickerStyle(.menu)
                    .labelsHidden()
                    .accessibilityLabel(Text("search.employer"))
            }
        } else {
            employerPicker
        }
        if inputs.employerKind == .exclude {
            ExcludedCompanyFields(companies: $inputs.excludedCompanies)
        } else if inputs.employerKind == .same {
            TextField("search.company", text: $inputs.company)
                .focused($editingCompany)
                .submitLabel(.done)
                .onSubmit { editingCompany = false }
                .accessibilityIdentifier("search-company")
        }
        Text("search.employerNotice").font(.caption)
            .foregroundStyle(Color.primary)
            .fixedSize(horizontal: false, vertical: true)
            .background(Color(.systemGroupedBackground))
            .accessibilityIdentifier("search-employer-notice")
    }

    private var employerPicker: some View {
        Picker("search.employer", selection: $inputs.employerKind) {
            Text("search.employerAny").tag(SearchEmployerKind.any)
            Text("search.employerSame").tag(SearchEmployerKind.same)
            Text("search.employerExclude").tag(SearchEmployerKind.exclude)
        }
        .accessibilityIdentifier("search-employer")
    }

    private var scales: some View {
        ForEach(inputs.shownScales, id: \.field) { scale in
            Picker(
                LocalizedStringKey("profile.field." + scale.key),
                selection: Binding(
                    get: { inputs.picked[scale.key] ?? 0 },
                    set: { inputs.picked[scale.key] = $0 }
                )
            ) {
                Text("search.any").tag(UInt32(0))
                ForEach(scale.choices, id: \.code) { choice in
                    Text(LocalizedStringKey("profile.value." + scale.key + "." + choice.key))
                        .tag(choice.code)
                }
            }
            .accessibilityIdentifier("search-field-" + scale.key)
        }
    }
}

private struct ExcludedCompanyFields: View {
    @Binding var companies: [String]
    @State private var entry = ""
    @FocusState private var editing: Bool

    var body: some View {
        ForEach(companies.indices, id: \.self) { index in
            Button {
                companies.remove(at: index)
            } label: {
                Label(companies[index], systemImage: "minus.circle")
            }
            .accessibilityLabel(
                Text(
                    verbatim: String(
                        format: NSLocalizedString("search.companyRemove", comment: ""),
                        companies[index]
                    ))
            )
            .accessibilityIdentifier("search-company-remove-\(index)")
        }
        Text("search.company")
            .font(.caption)
            .accessibilityHidden(true)
        TextEditor(text: $entry)
            .focused($editing)
            .frame(minHeight: 80)
            .accessibilityLabel(Text("search.company"))
            .accessibilityIdentifier("search-company-entry")
        Button("search.companyAdd") { append(legacy: false) }
            .disabled(entry.isEmpty)
            .accessibilityIdentifier("search-company-add")
        Button("search.companyImport") { append(legacy: true) }
            .disabled(entry.isEmpty)
            .accessibilityIdentifier("search-company-import")
    }

    private func append(legacy: Bool) {
        companies += searchPastedEmployerNames(text: entry, legacy: legacy)
        entry = ""
        editing = false
    }
}
