import SwiftUI

enum AppAppearance: String, CaseIterable {
    case system
    case light
    case dark

    static let preferenceKey = "app.appearance"

    var colorScheme: ColorScheme? {
        switch self {
        case .system:
            nil

        case .light:
            .light

        case .dark:
            .dark
        }
    }

    var label: LocalizedStringKey {
        switch self {
        case .system:
            "settings.appearance.system"

        case .light:
            "settings.appearance.light"

        case .dark:
            "settings.appearance.dark"
        }
    }
}

/// Main app entry point for DYApp iOS
@main
@MainActor
struct DYAppApp: App {
    @Environment(\.scenePhase) private var phase
    @StateObject private var identities = IdentitySession()
    @AppStorage(AppAppearance.preferenceKey) private var appearance = AppAppearance.system

    var body: some Scene {
        WindowGroup {
            LockGate(identities: identities)
                .preferredColorScheme(appearance.colorScheme)
                #if DEBUG
                    .overlay(alignment: .topLeading) { appearanceEvidence }
                #endif
        }
        .onChange(of: phase) {
            if $0 == .background { MailJob.schedule() }
            if $0 == .active { MailJob.wakeSearch() }
        }
    }

    #if DEBUG
        @ViewBuilder private var appearanceEvidence: some View {
            if ProcessInfo.processInfo.arguments.contains("--ui-test-appearance") {
                Text(verbatim: appearance.rawValue)
                    .accessibilityIdentifier("saved-appearance")
                    .allowsHitTesting(false)
            }
        }
    #endif

    init() {
        MailJob.register()
        NetworkType.startReporting()
    }
}
