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
        }
        .onChange(of: phase) {
            if $0 == .background { MailJob.schedule() }
            if $0 == .active { MailJob.wakeSearch() }
        }
    }

    init() {
        MailJob.register()
        NetworkType.startReporting()
    }
}
