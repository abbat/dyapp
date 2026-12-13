import SwiftUI

/// A device-change notice belongs to the current chat opening; acknowledgement never restores trust.
struct ChatVerificationNotice: View {
    @ObservedObject var feed: ChatFeed
    let peer: String
    @State private var busy = false
    @State private var failed = false

    var body: some View {
        if feed.verification[peer]?.newDevice == true {
            Text("chats.newDevice").font(.caption)
                .fixedSize(horizontal: false, vertical: true)
                .accessibilityIdentifier("chat-new-device-notice")
                .modifier(ProfileTextSizeEvidence())
            Button("chats.newDevice.ack", action: acknowledge)
                .disabled(busy)
                .accessibilityIdentifier("chat-new-device-ack")
                .modifier(ProfileTextSizeEvidence())
        }
        if failed {
            Text("chats.newDevice.failed").font(.caption)
                .accessibilityIdentifier("chat-new-device-error")
        }
    }

    private func acknowledge() {
        guard !busy, let context = feed.context else { return }
        busy = true
        failed = false
        Task {
            let acknowledged = await feed.acknowledgeContactDevices(peer, in: context)
            guard feed.isCurrent(context) else { return }
            busy = false
            failed = !acknowledged
        }
    }
}
