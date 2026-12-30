import Darwin
import SwiftUI

#if DEBUG && IOS_UI_FIXTURES
    import UIKit

    private struct AccessibilityAuditFixture: ViewModifier {
        private struct SmallButton: UIViewRepresentable {
            func makeUIView(context: Context) -> UIView {
                let container = UIView()
                let button = UIButton(type: .system)
                button.setTitle("+", for: .normal)
                button.isAccessibilityElement = true
                button.accessibilityIdentifier = "accessibility-audit-small-button"
                button.accessibilityLabel = "Small button"
                button.addAction(UIAction { _ in }, for: .touchUpInside)
                container.addSubview(button)
                button.translatesAutoresizingMaskIntoConstraints = false
                NSLayoutConstraint.activate([
                    button.centerXAnchor.constraint(equalTo: container.centerXAnchor),
                    button.centerYAnchor.constraint(equalTo: container.centerYAnchor),
                    button.widthAnchor.constraint(equalToConstant: 16),
                    button.heightAnchor.constraint(equalToConstant: 16),
                ])
                return container
            }

            func updateUIView(_ uiView: UIView, context: Context) {}
        }

        private struct AccessibleCaptions: View {
            var body: some View {
                Form {
                    Text(
                        verbatim: String(
                            format: NSLocalizedString("cache.saved.limit", comment: ""),
                            "256", "1", "10240"
                        )
                    )
                    .font(.caption)
                    .fixedSize(horizontal: false, vertical: true)
                    .accessibilityIdentifier("accessibility-audit-saved-limit")
                    DynamicCaption(
                        text: String(localized: "search.employerNotice"),
                        identifier: "accessibility-audit-employer-notice"
                    )
                }
            }
        }

        @ViewBuilder func body(content: Content) -> some View {
            if ProcessInfo.processInfo.arguments.contains("--ui-test-accessibility-audit") {
                SmallButton().frame(maxWidth: .infinity, maxHeight: .infinity)
            } else if ProcessInfo.processInfo.arguments.contains(
                "--ui-test-accessibility-text-audit")
            {
                AccessibleCaptions()
            } else {
                content
            }
        }
    }

    private func stageStickerImportDocuments() {
        let environment = ProcessInfo.processInfo.environment
        guard let input = environment["DYAPP_UI_TEST_IMPORT_STICKER_TAR"],
            let archive = Data(base64Encoded: input)
        else { return }
        do {
            let folder = try FileManager.default.url(
                for: .documentDirectory, in: .userDomainMask, appropriateFor: nil, create: true)
            try archive.write(
                to: folder.appendingPathComponent("CollectionValid.tar"), options: .atomic)
            try Data([1, 2, 3]).write(
                to: folder.appendingPathComponent("CollectionInvalid.tar"), options: .atomic)
        } catch {
            NSLog("Could not stage sticker import documents: \(error)")
        }
    }
#endif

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
                #if DEBUG && IOS_UI_FIXTURES
                    .modifier(AccessibilityAuditFixture())
                #endif
        }
        .onChange(of: phase) {
            if $0 == .background { MailJob.schedule() }
            if $0 == .active {
                MailJob.wakeSearch()
                resumeNetworkSelectionOnActive()
            }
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
        #if DEBUG && IOS_UI_FIXTURES
            stageStickerImportDocuments()
        #endif
        MailJob.register()
        NetworkType.startReporting()
    }
}

func startupReadyValue() -> String? {
    guard ProcessInfo.processInfo.arguments.contains("--startup-measurement") else {
        return nil
    }
    var info = rusage_info_v4()
    guard proc_pid_rusage(getpid(), RUSAGE_INFO_V4, &info) == 0 else {
        return nil
    }
    var timebase = mach_timebase_info_data_t()
    guard mach_timebase_info(&timebase) == KERN_SUCCESS else {
        return nil
    }
    let start = Double(info.ri_proc_start_abstime)
    let scale = Double(timebase.numer) / Double(timebase.denom)
    return String(UInt64(start * scale))
}
