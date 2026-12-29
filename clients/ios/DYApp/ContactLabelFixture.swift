#if DEBUG && IOS_UI_FIXTURES
    import SwiftUI

    struct ContactLabelEvidence: View {
        private let peer = "peer-abcdef"

        var body: some View {
            ContactLabel(peer: peer, view: sample("Public Peer", verified: true))
                .accessibilityIdentifier("contact-verified")
            ContactLabel(peer: peer, view: sample("Public Peer", verified: false))
                .accessibilityIdentifier("contact-unverified")
            ContactLabel(peer: peer, view: sample("Local Peer", verified: nil))
                .accessibilityIdentifier("contact-local")
        }

        private func sample(_ name: String, verified: Bool?) -> ContactNameView {
            ContactNameView(peerId: peer, name: name, verified: verified, photo: Data())
        }
    }
#endif
