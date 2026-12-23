import SwiftUI

// shortcut: static until the shared checker reads the live feed, then persist the interval app-wide.
/// Says updates are not published here yet; it sends no request and saves nothing.
struct UpdatesSection: View {
    #if os(iOS)
        @Environment(\.sizeCategory) private var contentSize
    #endif

    var body: some View {
        Section {
            interval
            Text(
                String(
                    format: NSLocalizedString("update.lastCheck", comment: ""),
                    NSLocalizedString("update.never", comment: "")
                ))
            Text("update.notPublished").accessibilityIdentifier("update-state")
            Button("update.check") {}
                .disabled(true)
                .accessibilityIdentifier("update-check")
        } header: {
            Text("settings.updates")
        }
    }

    @ViewBuilder private var interval: some View {
        #if os(iOS)
            if contentSize.isAccessibilityCategory {
                VStack(alignment: .leading, spacing: DesignSpacing.tight) {
                    Text("update.interval")
                    Text("update.every24h").foregroundStyle(.secondary)
                }
                .fixedSize(horizontal: false, vertical: true)
                .accessibilityElement(children: .ignore)
                .accessibilityLabel(Text("update.interval"))
                .accessibilityValue(Text("update.every24h"))
                .accessibilityIdentifier("update-interval")
            } else {
                intervalPicker
            }
        #else
            intervalPicker
        #endif
    }

    private var intervalPicker: some View {
        Picker("update.interval", selection: .constant(24)) {
            Text("update.every6h").tag(6)
            Text("update.every12h").tag(12)
            Text("update.every24h").tag(24)
            Text("update.every7d").tag(168)
        }
        .disabled(true)
        .accessibilityIdentifier("update-interval")
    }
}
