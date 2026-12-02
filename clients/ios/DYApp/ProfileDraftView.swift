import SwiftUI

enum ProfileDraftLoad: Sendable {
    case loaded(ProfileDraft?)
    case failed
}

private enum ProfileEligibility: Sendable {
    case ready
    case blocked(String)
    case failed
}

/// Per-identity local editor state; a prior peer-named root draft is copied once on first read.
struct ProfileDraftStore {
    let root: URL
    let candidate: IdentityCandidate
    let peerId: String

    var file: URL {
        RustBridge.networkDirectory(root: root, candidate: candidate)
            .appendingPathComponent("profile-draft.json")
    }

    private var oldFile: URL { root.appendingPathComponent("profile-draft-\(peerId).json") }

    func load() throws -> [String: UInt32]? {
        let files = FileManager.default
        let current = file
        if files.fileExists(atPath: current.path) {
            return try JSONDecoder().decode([String: UInt32].self, from: Data(contentsOf: current))
        }
        guard files.fileExists(atPath: oldFile.path) else { return nil }
        let data = try Data(contentsOf: oldFile)
        let values = try JSONDecoder().decode([String: UInt32].self, from: data)
        try data.write(to: current, options: .atomic)
        return values
    }

    func save(_ values: [String: UInt32]) throws {
        try JSONEncoder().encode(values).write(to: file, options: .atomic)
    }

    func save(_ values: [String: UInt32], birth: ProfileBirthParts) throws {
        try birth.validate()
        try save(birth.inserted(into: values))
    }
}

struct ProfilePublicField: Equatable {
    let scaleKey: String
    let choiceKey: String
}

/// An exact public projection of the saved draft. Zero means unpublished for every scale; a place
/// counts only when the picker offers it in `country`.
struct ProfilePublicPreview {
    let fields: [ProfilePublicField]
    let birth: ProfileBirthParts
    let country: String
    let place: UInt32?
    let youngest: UInt32?
    let oldest: UInt32?

    init(draft: [String: UInt32], country: String = "") throws {
        var selected: [ProfilePublicField] = []
        let scales = profileScales()
        let known = Set(scales.map(\.key)).union(ProfileBirthParts.keys).union([
            ProfileDraft.placeKey
        ])
        guard draft.keys.allSatisfy(known.contains) else { throw CocoaError(.fileReadCorruptFile) }
        let place = draft[ProfileDraft.placeKey]
        guard country.isEmpty || placeCountries().contains(country),
            place.map({ placeName(country: country, id: $0, lang: "en") != nil }) ?? true
        else { throw CocoaError(.fileReadCorruptFile) }
        for scale in scales {
            let code = draft[scale.key] ?? 0
            guard code != 0 else { continue }
            guard let choice = scale.choices.first(where: { $0.code == code }) else {
                throw CocoaError(.fileReadCorruptFile)
            }
            selected.append(ProfilePublicField(scaleKey: scale.key, choiceKey: choice.key))
        }
        let birth = ProfileBirthParts(draft: draft)
        let assessment = try birth.assessment()
        guard assessment.valid else { throw ProfileBirthError.invalid }
        fields = selected
        self.birth = birth
        self.country = country
        self.place = place
        youngest = assessment.youngest
        oldest = assessment.oldest
    }
}

/// A local draft editor. The shared Rust core supplies every numeric choice.
struct ProfileDraftView: View {
    let candidate: IdentityCandidate
    let peerId: String
    var resumedPublication: PublishedProfileSnapshot?
    @State private var values: [String: UInt32] = [:]
    @State private var savedValues: [String: UInt32] = [:]
    @State private var country = ""
    @State private var savedCountry = ""
    @State private var placeText = ""
    @State private var birthYear = ""
    @State private var birthMonth = ""
    @FocusState private var birthMonthFocused: Bool
    @State private var birthDay = ""
    @State private var savedBirthYear = ""
    @State private var savedBirthMonth = ""
    @State private var savedBirthDay = ""
    @State private var extras = ProfileExtraInputs()
    @State private var savedExtras = ProfileExtraInputs()
    @State private var status = ""
    @State private var readFailed = false
    @State private var isLoading = true
    @State private var loadedIdentity: String?
    @State private var saveTicket: UUID?
    @State private var isSaving = false
    @State private var pendingPublicationID: Data?
    @State private var savedDraft: ProfileDraft?
    @State private var confirmedAdult = false
    @State private var confirmedPublic = false
    @State private var publishBlock: String?
    @State private var eligibilityFailed = false
    @State private var eligibilityChecked = false
    @State private var isCheckingEligibility = false
    @State private var eligibilityRevision = 0
    @State private var profileRevision = 0
    @State private var isSolving = false
    @State private var isEditingPhotos = false
    #if os(macOS)
        @State private var previewing = false
    #endif

    private var editorIdentity: String { candidate.location.marker + ":" + peerId }
    private var hasSavedDraft: Bool { savedDraft != nil }

    private var hasUnsavedEdits: Bool {
        values != savedValues || country != savedCountry || birthYear != savedBirthYear
            || birthMonth != savedBirthMonth || birthDay != savedBirthDay
            || extras.tracked != savedExtras.tracked
    }

    private var canConfirmPublication: Bool {
        !hasUnsavedEdits && !isLoading && !isSaving && !isSolving && !isEditingPhotos && !readFailed
    }
    private var canPrepareProof: Bool {
        canConfirmPublication && hasSavedDraft && confirmedAdult && confirmedPublic
            && eligibilityChecked && publishBlock == nil && !eligibilityFailed
            && !isCheckingEligibility
    }

    private var form: some View {
        ScrollingForm {
            ProfilePhotosSection(
                candidate: candidate, peerId: peerId,
                disabled: isLoading || readFailed || isSaving || isSolving,
                isEditing: $isEditingPhotos
            ) {
                invalidateConsent()
            }.id(editorIdentity)
            ForEach(profileScales(), id: \.field) { scale in
                // An interpolated key would look up "profile.field.%@"; concatenate instead.
                Picker(
                    LocalizedStringKey("profile.field." + scale.key),
                    selection: Binding(
                        get: { values[scale.key] ?? 0 },
                        set: { values[scale.key] = $0 }
                    )
                ) {
                    Text("profile.unset").tag(UInt32(0))
                    ForEach(scale.choices, id: \.code) { choice in
                        Text(LocalizedStringKey("profile.value." + scale.key + "." + choice.key))
                            .tag(choice.code)
                    }
                }
                .disabled(isLoading || readFailed || isSaving || isSolving)
                .accessibilityIdentifier("profile-field-" + scale.key)
            }
            ProfileExtraFields(
                inputs: $extras, disabled: isLoading || readFailed || isSaving || isSolving)
            PlacePicker(
                country: $country,
                place: Binding(
                    get: { values[ProfileDraft.placeKey] },
                    set: { values[ProfileDraft.placeKey] = $0 }
                ), text: $placeText, disabled: isLoading || readFailed || isSaving || isSolving)
            TextField("profile.birthYear", text: $birthYear)
                .disabled(isLoading || readFailed || isSaving || isSolving)
                .accessibilityIdentifier("profile-birth-year")
            TextField("profile.birthMonth", text: $birthMonth)
                .disabled(isLoading || readFailed || isSaving || isSolving)
                .focused($birthMonthFocused)
                .onSubmit { birthMonthFocused = false }
                .accessibilityIdentifier("profile-birth-month")
            TextField("profile.birthDay", text: $birthDay)
                .disabled(isLoading || readFailed || isSaving || isSolving)
                .accessibilityIdentifier("profile-birth-day")
            Button("profile.save") { Task { await save() } }
                .disabled(isLoading || readFailed || isSaving || isSolving)
                .accessibilityIdentifier("profile-save")
            previewEntry
                .disabled(isLoading || isSaving || isSolving)
                .accessibilityIdentifier("profile-preview")
            if !status.isEmpty {
                Text(LocalizedStringKey(status))
                    .accessibilityIdentifier("profile-status")
            }
            if isLoading { Text("profile.loading") }
            if isSaving { Text("profile.saving") }
            Section {
                if let id = pendingPublicationID {
                    Button("profile.cancelPublication", role: .destructive) {
                        Task { await cancelPublication(id) }
                    }
                    .disabled(isSolving)
                    .accessibilityIdentifier("profile-cancel-pending")
                }
                Toggle("profile.confirmAdult", isOn: $confirmedAdult)
                    .disabled(!canConfirmPublication)
                    .accessibilityIdentifier("profile-confirm-adult")
                Toggle("profile.confirmPublic", isOn: $confirmedPublic)
                    .disabled(!canConfirmPublication)
                    .accessibilityIdentifier("profile-confirm-public")
                Text(eligibilityStatus)
                    .accessibilityIdentifier("profile-publish-eligibility")
                ProfileProofControls(
                    candidate: candidate, peerId: peerId, canPrepare: { canPrepareProof },
                    attested: confirmedAdult, resetToken: profileRevision,
                    savedDraft: savedDraft, hasUnsavedEdits: hasUnsavedEdits,
                    resumedPublication: resumedPublication,
                    isSolving: $isSolving, clearConfirmations: clearConfirmations
                ).id(editorIdentity)
            }
        }
        .navigationTitle("profile.title")
        .task(id: editorIdentity) {
            guard !Task.isCancelled, loadedIdentity != editorIdentity else { return }
            await load()
            await readPendingPublication()
        }
        .task(id: [isSolving ? 1 : 0, resumedPublication?.version ?? 0]) {
            if !isSolving { await readPendingPublication() }
        }
        .onChange(of: values) { _ in invalidateConsent() }
        .onChange(of: country) { _ in invalidateConsent() }
        .onChange(of: birthYear) { _ in invalidateConsent() }
        .onChange(of: birthMonth) { _ in invalidateConsent() }
        .onChange(of: birthDay) { _ in invalidateConsent() }
        .onChange(of: extras) { _ in invalidateConsent() }
        .onChange(of: confirmedAdult) { _ in Task { await checkEligibility() } }
        .onChange(of: confirmedPublic) { _ in Task { await checkEligibility() } }
    }

    private var eligibilityStatus: LocalizedStringKey {
        if !hasSavedDraft { return "profile.saveBeforePublish" }
        if hasUnsavedEdits { return "profile.saveChangesBeforePublish" }
        if isSolving { return "profile.proofWorking" }
        if isCheckingEligibility { return "profile.checkingEligibility" }
        if eligibilityFailed { return "profile.eligibilityFailed" }
        // An interpolated key would look up "profile.publishBlocked.%@"; concatenate instead.
        if let publishBlock { return LocalizedStringKey("profile.publishBlocked." + publishBlock) }
        if !confirmedAdult { return "profile.publishBlocked.notAttested" }
        if !confirmedPublic { return "profile.confirmPublicRequired" }
        return "profile.eligible"
    }
}

extension ProfileDraftView {
    @MainActor
    private func resetFields() {
        isLoading = true
        readFailed = false
        status = ""
        savedDraft = nil
        values = [:]
        savedValues = [:]
        country = ""
        savedCountry = ""
        placeText = ""
        birthYear = ""
        birthMonth = ""
        birthDay = ""
        savedBirthYear = ""
        savedBirthMonth = ""
        savedBirthDay = ""
        extras = ProfileExtraInputs()
        savedExtras = extras
    }

    @MainActor
    private func readPendingPublication() async {
        let identity = ChatIdentity(candidate: candidate, peerId: peerId)
        let id = await ForegroundChatIO.perform {
            try? RustBridge.pendingPublication(for: identity)
        }
        guard !Task.isCancelled, loadedIdentity == editorIdentity else { return }
        pendingPublicationID = id
    }

    @MainActor
    private func cancelPublication(_ id: Data) async {
        guard loadedIdentity == editorIdentity, pendingPublicationID == id else { return }
        let identity = ChatIdentity(candidate: candidate, peerId: peerId)
        let cancelled = await ForegroundChatIO.perform {
            (try? RustBridge.cancelPendingPublication(for: identity, id: id)) ?? false
        }
        guard !Task.isCancelled, loadedIdentity == editorIdentity else { return }
        if cancelled { pendingPublicationID = nil }
        await readPendingPublication()
    }

    @MainActor
    private func load() async {
        (saveTicket, isSaving) = (nil, false)
        pendingPublicationID = nil
        resetFields()
        invalidateConsent()
        let selected = candidate
        let selectedPeer = peerId
        let result = await IdentityIO.performProfile { () -> ProfileDraftLoad in
            do {
                return .loaded(try RustBridge.loadProfileDraft(for: selected, peerId: selectedPeer))
            } catch {
                return .failed
            }
        }
        guard !Task.isCancelled else { return }
        loadedIdentity = editorIdentity
        switch result {
        case .loaded(let decoded):
            if let decoded {
                savedDraft = decoded
                values = decoded.values.filter { !ProfileBirthParts.keys.contains($0.key) }
                country = decoded.country
                savedCountry = country
                placeText =
                    values[ProfileDraft.placeKey]
                    .flatMap { placeName(country: country, id: $0, lang: placeLang()) }.map(
                        placeLabel) ?? ""
                let birth = ProfileBirthParts(draft: decoded.values)
                birthYear = birth.year.map(String.init) ?? ""
                birthMonth = birth.month.map(String.init) ?? ""
                birthDay = birth.day.map(String.init) ?? ""
                savedValues = values
                savedBirthYear = birthYear
                savedBirthMonth = birthMonth
                savedBirthDay = birthDay
                extras = ProfileExtraInputs(draft: decoded)
                savedExtras = extras
            }

        case .failed:
            readFailed = true
            status = "profile.readFailed"
        }
        isLoading = false
    }

    @MainActor
    private func save() async {
        guard !isLoading && !isSaving && !readFailed else { return }
        guard placeText.isEmpty || values[ProfileDraft.placeKey] != nil else {
            status = "profile.placeUnknown"
            return
        }
        do {
            let birth = try ProfileBirthParts(
                yearText: birthYear, monthText: birthMonth, dayText: birthDay)
            try birth.validate()
            let draft = try extras.inserted(
                into: ProfileDraft(values: birth.inserted(into: values), country: country))
            let selected = candidate
            let selectedPeer = peerId
            let ticket = UUID()
            (saveTicket, status, isSaving) = (ticket, "", true)
            clearConfirmations()
            let refusal = await IdentityIO.performProfile { () -> String? in
                do {
                    try RustBridge.storeProfileDraft(
                        for: selected, peerId: selectedPeer, draft: draft)
                    return nil
                } catch {
                    return profileSaveStatus(error)
                }
            }
            guard saveTicket == ticket else { return }
            (saveTicket, isSaving) = (nil, false)
            status = refusal ?? "profile.saved"
            if refusal == nil {
                extras = ProfileExtraInputs(draft: draft, unchangedInterests: savedExtras.interests)
                savedExtras = extras
                savedDraft = draft
                savedValues = values
                savedCountry = country
                savedBirthYear = birthYear
                savedBirthMonth = birthMonth
                savedBirthDay = birthDay
                invalidateConsent()
            }
        } catch ProfileBirthError.invalid {
            status = "profile.invalidBirthDate"
        } catch let refusal as ProfileInputError {
            status = refusal.rawValue
        } catch {
            status = "profile.saveFailed"
        }
    }

    @MainActor
    private func invalidateConsent() {
        profileRevision += 1
        clearConfirmations()
    }

    @MainActor
    private func clearConfirmations() {
        eligibilityRevision += 1
        confirmedAdult = false
        confirmedPublic = false
        publishBlock = nil
        eligibilityFailed = false
        eligibilityChecked = false
        isCheckingEligibility = false
    }

    @MainActor
    private func checkEligibility() async {
        eligibilityRevision += 1
        let revision = eligibilityRevision
        guard hasSavedDraft, !hasUnsavedEdits, !isLoading, !isSaving, !isSolving, !readFailed else {
            isCheckingEligibility = false
            return
        }
        eligibilityChecked = false
        isCheckingEligibility = true
        let selected = candidate
        let selectedPeer = peerId
        let attested = confirmedAdult
        let result = await IdentityIO.performProfile { () -> ProfileEligibility in
            do {
                if let block = try RustBridge.publicationBlock(
                    for: selected, peerId: selectedPeer,
                    attested: attested)
                {
                    return .blocked(block)
                }
                return .ready
            } catch {
                return .failed
            }
        }
        guard !Task.isCancelled && revision == eligibilityRevision else { return }
        isCheckingEligibility = false
        eligibilityChecked = true
        switch result {
        case .ready:
            publishBlock = nil
            eligibilityFailed = false

        case .blocked(let block):
            publishBlock = block
            eligibilityFailed = false

        case .failed:
            eligibilityFailed = true
            eligibilityChecked = false
        }
    }
}

extension ProfileDraftView {
    @ViewBuilder var body: some View {
        #if os(macOS)
            // Swapped in by state, as a navigation link in the macOS 12 detail column leaves no way back.
            if previewing {
                VStack(alignment: .leading) {
                    Button("view.back") { previewing = false }.accessibilityIdentifier("view-back")
                        .padding()
                    ProfilePreviewView(candidate: candidate, peerId: peerId)
                }
            } else {
                form
            }
        #else
            form
        #endif
    }

    @ViewBuilder private var previewEntry: some View {
        #if os(macOS)
            Button("profile.preview") { previewing = true }
        #else
            NavigationLink("profile.preview") {
                ProfilePreviewView(candidate: candidate, peerId: peerId)
            }
        #endif
    }
}
