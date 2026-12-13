import SwiftUI

struct DiagnosticDetails: View {
    let text: String
    let identifier: String

    var body: some View {
        DisclosureGroup("details") {
            Text(verbatim: text).font(.caption).textSelection(.enabled)
                .accessibilityIdentifier(identifier)
        }
    }
}

@MainActor
struct ClientDiagnostics: View {
    private struct Snapshot: Sendable {
        let received: UInt64?
        let sent: UInt64?
        let storage: UInt64?
    }

    @ObservedObject var feed: ChatFeed
    @State private var snapshot: Snapshot?
    @State private var loading = false

    var body: some View {
        Section("diagnostics.title") {
            metric("diagnostics.received", snapshot?.received)
            metric("diagnostics.sent", snapshot?.sent)
            metric("diagnostics.storage", snapshot?.storage)
            if loading { ProgressView() }
            Button("diagnostics.refresh") { Task { await refresh() } }
                .disabled(loading)
                .accessibilityIdentifier("diagnostics-refresh")
                .modifier(ProfileTextSizeEvidence())
        }
        .task { await refresh() }
    }

    private func metric(_ key: String, _ bytes: UInt64?) -> some View {
        VStack(alignment: .leading) {
            Text(LocalizedStringKey(key)).accessibilityIdentifier(key + "-label")
            if let bytes {
                Text(verbatim: String(bytes))
                    .accessibilityIdentifier("\(key)-bytes")
            } else {
                Text("diagnostics.unavailable").accessibilityIdentifier(key + "-unavailable")
            }
        }
    }

    private func refresh() async {
        guard !loading, let context = feed.context else { return }
        loading = true
        defer { loading = false }
        let result = await feed.call(context) { session in
            let traffic = session.clientTraffic()
            return Snapshot(
                received: traffic?.received, sent: traffic?.sent,
                storage: session.messageStoreBytes())
        }
        guard !Task.isCancelled, feed.isCurrent(context) else { return }
        snapshot = try? result.get()
    }
}
