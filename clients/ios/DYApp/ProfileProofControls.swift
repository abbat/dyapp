import SwiftUI

private enum ProfileProofStart: Sendable {
    case confirmed(ProfileSolveSession, Data)
    case refused(String)
}

private enum ProfilePublishAttempt: Sendable {
    case published(PublishedProfileSnapshot)
    case failed(String)
}

func publicationErrorKey(_ error: Error) -> String {
    let message = String(describing: error)
    if message.contains("blocked: underage") { return "profile.publishError.underage" }
    if message.contains("blocked: notAttested") { return "profile.publishError.notAttested" }
    if message.contains("blocked: invalidBirthDate") {
        return "profile.publishError.invalidBirthDate"
    }
    if message.contains("notConnected") { return "profile.publishError.notConnected" }
    if message.contains("unsolved") { return "profile.publishError.unsolved" }
    if message.contains("readback differs") { return "profile.publishError.readback" }
    return "profile.publishError.generic"
}

/// Prepare the saved profile proof in cancellable, persisted Rust steps.
struct ProfileProofControls: View {
    let candidate: IdentityCandidate
    let peerId: String
    let canPrepare: @MainActor () -> Bool
    let attested: Bool
    let resetToken: Int
    let savedDraft: ProfileDraft?
    let hasUnsavedEdits: Bool
    let resumedPublication: PublishedProfileSnapshot?
    @Binding var isSolving: Bool
    let clearConfirmations: @MainActor () -> Void

    @State private var session: ProfileSolveSession?
    @State private var cancelRequested = false
    @State private var proofReady = false
    @State private var proofCancelled = false
    @State private var proofFailed = false
    @State private var nextNonce: UInt64 = 0
    @State private var isPublishing = false
    @State private var opening = UUID()
    @State private var publishErrorKey: String?
    @State private var published: PublishedProfileSnapshot?
    @State private var publishedPreview: ProfilePublicPreview?

    var body: some View {
        Group {
            Button(
                LocalizedStringKey(
                    publishErrorKey != nil
                        ? "profile.retryPublish"
                        : proofCancelled || proofFailed ? "profile.retryProof" : "profile.publish")
            ) {
                let expectedOpening = opening
                Task { await prepareProof(in: expectedOpening) }
            }
            .disabled(!canPrepare())
            .accessibilityIdentifier("profile-prepare-publish")
            if isSolving && !isPublishing {
                ProgressView()
                Button("profile.cancelProof") { cancelProof() }
                    .disabled(cancelRequested)
                    .accessibilityIdentifier("profile-cancel-proof")
            }
            if isPublishing {
                ProgressView()
                Text("profile.publishing")
                    .accessibilityIdentifier("profile-publish-status")
            }
            if nextNonce > 0 && !proofReady {
                HStack {
                    Text("profile.proofNonce")
                    Spacer()
                    Text(verbatim: String(nextNonce))
                }
                .accessibilityIdentifier("profile-proof-progress")
            }
            if proofReady && published == nil { Text("profile.proofReady") }
            if proofCancelled { Text("profile.proofCancelled") }
            if proofFailed { Text("profile.proofFailed") }
            if let publishErrorKey {
                Text(LocalizedStringKey(publishErrorKey))
                    .accessibilityIdentifier("profile-publish-error")
            }
            if let published, let publishedPreview {
                publishedReadback(published, preview: publishedPreview)
            }
            ProfileHideControls(
                candidate: candidate, peerId: peerId, publishedVersion: published?.version,
                disabled: isSolving || isPublishing, onHidden: clearPublication
            )
            .id(candidate.location.marker + ":" + peerId)
        }
        .task(id: resumedPublication?.version) { await restoreReadback() }
        .onChange(of: resetToken) { _ in
            cancelProof()
            resetProofState()
        }
        .onDisappear {
            opening = UUID()
            session?.cancel()
            session = nil
            isPublishing = false
            isSolving = false
        }
    }

    @MainActor
    private func resetProofState() {
        proofReady = false
        proofCancelled = false
        proofFailed = false
        nextNonce = 0
        publishErrorKey = nil
    }

    @MainActor
    private func clearPublication() {
        opening = UUID()
        resetProofState()
        published = nil
        publishedPreview = nil
    }

    @MainActor
    private func prepareProof(in expectedOpening: UUID) async {
        guard opening == expectedOpening, canPrepare(), !isSolving, !isPublishing, let savedDraft
        else { return }
        let confirmedAdult = attested
        clearConfirmations()
        isSolving = true
        cancelRequested = false
        resetProofState()
        let start = await confirm(savedDraft, attested: confirmedAdult)
        guard opening == expectedOpening else { return }
        guard !Task.isCancelled else {
            isSolving = false
            return
        }
        switch start {
        case let .confirmed(opened, id):
            session = opened
            await runSteps(opened, id: id, in: expectedOpening)

        case .refused(let error):
            isSolving = false
            publishErrorKey = error
        }
    }

    @MainActor
    private func confirm(_ draft: ProfileDraft, attested: Bool) async -> ProfileProofStart {
        let identity = ChatIdentity(candidate: candidate, peerId: peerId)
        return await IdentityIO.performProfile {
            do {
                let opened = try RustBridge.profileSolveSession(
                    for: identity.candidate, peerId: identity.peerId)
                let id = try RustBridge.confirmProfilePublication(
                    for: identity, expected: draft, attested: attested)
                return .confirmed(opened, id)
            } catch {
                return .refused(publicationErrorKey(error))
            }
        }
    }

    @MainActor
    private func runSteps(
        _ opened: ProfileSolveSession, id: Data, in expectedOpening: UUID
    ) async {
        while true {
            if cancelRequested {
                await cancelSavedProof(id, in: expectedOpening)
                return
            }
            let result = await opened.runSavedStep(id: id)
            guard opening == expectedOpening else {
                opened.cancel()
                return
            }
            guard !Task.isCancelled else {
                opened.cancel()
                session = nil
                isSolving = false
                return
            }
            if cancelRequested {
                await cancelSavedProof(id, in: expectedOpening)
                return
            }
            switch result {
            case .failed:
                session = nil
                isSolving = false
                proofFailed = true
                return

            case .progress(let progress):
                nextNonce = progress.nextNonce
                if progress.solved {
                    session = nil
                    proofReady = true
                    await publish(id: id)
                    return
                }
            }
        }
    }

    @MainActor
    private func cancelProof() {
        guard isSolving && !isPublishing else { return }
        cancelRequested = true
        session?.cancel()
    }

    @MainActor
    private func cancelSavedProof(_ id: Data, in expectedOpening: UUID) async {
        let identity = ChatIdentity(candidate: candidate, peerId: peerId)
        let cancelled = await ForegroundChatIO.perform {
            (try? RustBridge.cancelPendingPublication(for: identity, id: id)) ?? false
        }
        guard opening == expectedOpening else { return }
        session = nil
        isSolving = false
        proofCancelled = cancelled
        proofFailed = !cancelled
    }

    @MainActor
    private func publish(id: Data) async {
        isPublishing = true
        let expectedOpening = opening
        let identity = ChatIdentity(candidate: candidate, peerId: peerId)
        let outcome = await IdentityIO.performProfile { () -> ProfilePublishAttempt in
            do {
                return .published(try RustBridge.publishProfile(for: identity, id: id))
            } catch {
                return .failed(publicationErrorKey(error))
            }
        }
        guard opening == expectedOpening else { return }
        isPublishing = false
        isSolving = false
        guard !Task.isCancelled else { return }
        switch outcome {
        case .published(let snapshot):
            showReadback(snapshot)

        case .failed(let key):
            publishErrorKey = key
        }
    }

    @MainActor
    private func restoreReadback() async {
        guard let resumedPublication else { return }
        let expected = opening
        let selected = candidate
        let selectedPeer = peerId
        let read = await IdentityIO.performProfile {
            try? RustBridge.visibility(for: selected, peerId: selectedPeer)
        }
        guard !Task.isCancelled, opening == expected, let read, !read.hidden,
            read.version == resumedPublication.version,
            resumedPublication.version > (published?.version ?? 0)
        else { return }
        showReadback(resumedPublication)
    }

    @MainActor
    private func showReadback(_ snapshot: PublishedProfileSnapshot) {
        do {
            let draft = snapshot.draft
            publishedPreview = try ProfilePublicPreview(draft: draft.values, country: draft.country)
            published = snapshot
        } catch {
            publishErrorKey = "profile.publishError.readback"
        }
    }

    private func publishedReadback(
        _ snapshot: PublishedProfileSnapshot,
        preview: ProfilePublicPreview
    ) -> some View {
        let pending = snapshot.pending || hasUnsavedEdits || savedDraft != snapshot.draft
        let key = pending ? "profile.publishedPending" : "profile.published"
        return VStack(alignment: .leading) {
            Text(LocalizedStringKey(key)).accessibilityIdentifier(key)
                .modifier(ProfileTextSizeEvidence())
            HStack {
                if !pending { Text("profile.publishedVersion") }
                Text(verbatim: String(snapshot.version))
            }
            ProfilePublicRows(preview: preview, draft: snapshot.draft)
            Text("profile.publicDisclosure")
            if preview.birth.year != nil && preview.birth.month != nil && preview.birth.day != nil {
                Text("profile.fullDateDisclosure")
            }
        }
        .accessibilityIdentifier("profile-published-readback")
    }
}
