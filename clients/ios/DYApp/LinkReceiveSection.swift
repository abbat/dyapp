import SwiftUI

@MainActor
struct LinkReceiveSection: View {
    private struct Comparison {
        let handle: ProfileAdoptionReview
        let snapshot: LinkReviewSnapshot
    }

    private struct Invitation: @unchecked Sendable {
        let receiver: MobileLinkReceiver
        let code: String
        let matrix: MobileQrMatrix
        let context: ChatFeed.Context
    }


    @Environment(\.displayScale) private var displayScale
    @ObservedObject var feed: ChatFeed
    var wizard = false
    let installed: (String?) -> Void
    @State private var invitation: Invitation?
    @State private var opening = UUID()
    @State private var busy = false
    @State private var failed = false
    @State private var expired = false
    @State private var destination: IdentityUpdate?
    @State private var review: Comparison?
    @State private var reviewOpening = UUID()

    var body: some View {
        Section {
            VStack(alignment: .leading, spacing: 12) { receiveControls }
                .buttonStyle(.borderless)
                .onChange(of: feed.owner) { _ in
                    opening = UUID()
                    busy = false
                    _ = invitation?.receiver.cancel()
                    invitation = nil
                    destination = nil
                    review = nil
                    failed = false
                    expired = false
                }
                .onDisappear {
                    opening = UUID()
                    busy = false
                    _ = invitation?.receiver.cancel()
                    invitation = nil
                    destination = nil
                    review = nil
                }
        }
    }

    private var receiveControls: some View {
        Group {
            if let destination {
                destinationControls(destination)
            } else if let invitation {
                Text("link.receive.waiting").font(.caption)
                    .accessibilityIdentifier("link-receive-waiting")
                qr(invitation.matrix)
                Text(verbatim: invitation.code).textSelection(.enabled)
                    .accessibilityIdentifier("link-receive-code")
                Button("link.receive.check") { check(invitation) }
                    .disabled(busy)
                    .accessibilityIdentifier("link-receive-check")
                Button("search.cancel") {
                    if invitation.receiver.cancel() == .cancelled {
                        self.invitation = nil
                        failed = false
                        expired = false
                    }
                }
                .accessibilityIdentifier("link-receive-cancel")
            } else {
                Text("link.receive.intro").font(.caption)
                Button("link.receive.start", action: start)
                    .disabled(busy || feed.context == nil)
                    .accessibilityIdentifier("link-receive-start")
            }
            if busy { ProgressView() }
            if expired {
                Text("devices.code.expired").font(.caption)
            } else if failed {
                Text("devices.uncertain").font(.caption)
            }
        }
    }

    private func destinationControls(_ update: IdentityUpdate) -> some View {
        let ticket = opening
        let comparisonTicket = reviewOpening
        return VStack(alignment: .leading) {
            if case let .ready(_, peerId) = update.resolution {
                Text(verbatim: peerId).textSelection(.enabled)
                    .accessibilityIdentifier("link-receive-peer")
            }
            if let review {
                LinkAdoptionControls(
                    review: review.handle,
                    snapshot: review.snapshot,
                    refresh: {
                        guard opening == ticket, reviewOpening == comparisonTicket else { return }
                        reviewOpening = UUID()
                        self.review = nil
                        prepareReview(update)
                    },
                    dismiss: {
                        guard opening == ticket, reviewOpening == comparisonTicket else { return }
                        reviewOpening = UUID()
                        self.review = nil
                    },
                    completed: {
                        guard reviewOpening == comparisonTicket else { return }
                        continueAfterInstall(update, in: ticket)
                    }
                )
                .id(reviewOpening)
            } else {
                Button("link.receive.review") { prepareReview(update) }
                    .disabled(busy)
                    .accessibilityIdentifier("link-receive-review")
            }
            Button("network.continue") { continueAfterInstall(update, in: ticket) }
                .disabled(busy || review != nil)
                .accessibilityIdentifier("link-receive-continue")
        }
        .buttonStyle(.borderless)
    }

    private func continueAfterInstall(_ update: IdentityUpdate, in ticket: UUID) {
        guard opening == ticket, destination == update else { return }
        opening = UUID()
        destination = nil
        review = nil
        installed(update.durabilityDetail)
    }

    private func prepareReview(_ update: IdentityUpdate) {
        guard !busy, destination == update,
            case let .ready(candidate, peerId) = update.resolution
        else { return }
        let ticket = opening
        busy = true
        failed = false
        Task {
            let result = await IdentityIO.performBlocking {
                Result { try RustBridge.prepareLinkReview(for: candidate.location, peerId: peerId) }
            }
            guard opening == ticket, destination == update else { return }
            busy = false
            switch result {
            case .success(let prepared):
                reviewOpening = UUID()
                review = Comparison(handle: prepared, snapshot: prepared.snapshot())

            case .failure:
                failed = true
            }
        }
    }

    private func qr(_ matrix: MobileQrMatrix) -> some View {
        Canvas { context, size in
            let side = Int(matrix.size)
            guard side > 0 else { return }
            let total = CGFloat(side + 8)
            let pixels = (min(size.width, size.height) * displayScale / total).rounded(.down)
            guard pixels >= 1 else { return }
            let step = pixels / displayScale
            let left =
                ((size.width - total * step) * displayScale / 2).rounded(.down)
                / displayScale
            let top =
                ((size.height - total * step) * displayScale / 2).rounded(.down)
                / displayScale
            var path = Path()
            for (index, dark) in matrix.modules.enumerated() where dark {
                path.addRect(
                    CGRect(
                        x: left + CGFloat(index % side + 4) * step,
                        y: top + CGFloat(index / side + 4) * step,
                        width: step, height: step))
            }
            context.fill(path, with: .color(.black))
        }
        .frame(width: 200, height: 200)
        .background(.white)
        .accessibilityLabel(Text("link.receive.qr"))
    }

    private func start() {
        #if IOS_UI_FIXTURES
            NSLog("LinkReceive start action")
        #endif
        guard !busy, let context = feed.context else { return }
        let ticket = opening
        let wizard = wizard
        expired = false
        busy = true
        failed = false
        Task {
            let result = await IdentityIO.performBlocking {
                Result {
                    let identity = context.identity
                    let receiver = try MobileLinkReceiver.start(
                        registry: RustBridge.identityStore().registry,
                        id: identity.candidate.location.marker, expectedPeer: identity.peerId,
                        wizard: wizard)
                    return try Invitation(
                        receiver: receiver, code: receiver.code(), matrix: receiver.qrMatrix(),
                        context: context)
                }
            }
            guard opening == ticket, feed.isCurrent(context) else {
                #if IOS_UI_FIXTURES
                    NSLog("LinkReceive discarded retired opening")
                #endif
                if case let .success(value) = result { _ = value.receiver.cancel() }
                return
            }
            busy = false
            if case let .success(value) = result {
                invitation = value
                #if IOS_UI_FIXTURES
                    if ProcessInfo.processInfo.arguments.contains("--ui-test-link-auto-approve") {
                        busy = true
                        let approved = await IdentityIO.performBlocking {
                            autoApproveLinkForUI(value.code)
                        }
                        guard opening == ticket, feed.isCurrent(context) else { return }
                        busy = false
                        if invitation?.code == value.code { failed = !approved }
                    }
                #endif
            } else {
                failed = true
            }
        }
    }

    private func check(_ value: Invitation) {
        guard !busy, feed.isCurrent(value.context) else { return }
        let ticket = opening
        busy = true
        failed = false
        Task {
            let (result, phase, update) = await IdentityIO.performBlocking {
                let result = Result { try value.receiver.poll() }
                let phase = value.receiver.phase()
                let receipt = phase == .completed ? try? value.receiver.result() : nil
                let update: IdentityUpdate?
                if case let .installed(selection)? = receipt {
                    update = try? IdentityUpdate(native: selection)
                    #if IOS_UI_FIXTURES
                        if let update {
                            do {
                                try seedLinkedDraftForUI(update)
                            } catch {
                                NSLog("LinkReceive fixture draft failed: \(error)")
                            }
                        }
                    #endif
                } else {
                    update = nil
                }
                return (result, phase, update)
            }
            guard opening == ticket, feed.isCurrent(value.context) else { return }
            busy = false
            if phase == .completed {
                invitation = nil
                if let update {
                    destination = update
                } else {
                    failed = true
                }
            } else if feed.isCurrent(value.context), invitation != nil {
                expired = deviceLinkCodeStatus(text: value.code) == .expired
                switch phase {
                case .waiting where expired:
                    _ = value.receiver.cancel()
                    invitation = nil
                    failed = true

                case .waiting, .receiving, .installing:
                    if case .failure = result { failed = true }

                case .cancelled, .completed, .failed, .interrupted, .invalidated:
                    invitation = nil
                    failed = true
                }
            }
        }
    }
}
