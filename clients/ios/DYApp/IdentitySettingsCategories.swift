import SwiftUI

extension IdentitySlot.State {
    var inventoryLabel: LocalizedStringKey {
        switch self {
        case .pending:
            "settings.pending"

        case .ready:
            "settings.unavailable"

        case .deleting:
            "settings.deleting"

        case .damaged:
            "settings.damaged"
        }
    }
}

enum SettingsCategory: CaseIterable, Identifiable {
    case appearance
    case privacy
    case notifications
    case photos
    case account
    case about

    var id: String {
        switch self {

        case .appearance:
            "settings-appearance"

        case .privacy:
            "settings-privacy"

        case .notifications:
            "settings-notifications"

        case .photos:
            "settings-photos"

        case .account:
            "settings-account"

        case .about:
            "settings-about"
        }
    }

    var icon: String {
        switch self {
        case .appearance:
            "paintpalette"

        case .privacy:
            "shield"

        case .notifications:
            "bell"

        case .photos:
            "photo"

        case .account:
            "person"

        case .about:
            "info.circle"
        }
    }

    var title: LocalizedStringKey {
        switch self {

        case .appearance:
            "settings.appearance"

        case .privacy:
            "privacy.title"

        case .notifications:
            "notice.title"

        case .photos:
            "photos.title"

        case .account:
            "account.title"

        case .about:
            "about.title"
        }
    }
}

extension IdentitySettingsView {
    @ViewBuilder func settingsHub(selection: Binding<SettingsCategory?>) -> some View {
        ForEach(SettingsCategory.allCases) { category in
            #if os(iOS)
                Button {
                    selection.wrappedValue = category
                } label: {
                    HStack {
                        Image(systemName: category.icon).accessibilityHidden(true)
                        Text(category.title)
                        Spacer()
                        Image(systemName: "chevron.forward").accessibilityHidden(true)
                    }
                    .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                .accessibilityIdentifier(category.id)
                #if DEBUG && IOS_UI_FIXTURES
                    .modifier(SettingsTextSizeEvidence())
                #endif
            #else
                NavigationLink(destination: settingsDetail(category)) {
                    HStack {
                        Image(systemName: category.icon).accessibilityHidden(true)
                        Text(category.title)
                    }
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .contentShape(Rectangle())
                }
                .accessibilityIdentifier(category.id)
            #endif
        }
    }

    func settingsDetail(_ category: SettingsCategory) -> IdentitySettingsView {
        var detail = IdentitySettingsView(
            candidate: candidate, peerId: peerId, feed: feed,
            identities: identities, category: category)
        detail.openNetwork = openNetwork
        return detail
    }

    #if os(iOS)
        func settingsBack(
            contentSize: ContentSizeCategory, _ back: @escaping () -> Void
        ) -> some View {
            Button(action: back) {
                Label("settings.title", systemImage: "chevron.backward")
            }
            .accessibilityIdentifier("settings-category-back")
            #if DEBUG && IOS_UI_FIXTURES
                .modifier(SettingsTextSizeEvidence(contentSize: contentSize))
            #endif
        }
    #endif
}

extension View {
    @ViewBuilder func settingsCategoryHeading(_ category: SettingsCategory?) -> some View {
        #if os(iOS)
            self.toolbar {
                ToolbarItemGroup(placement: .principal) {
                    if let category {
                        HStack {
                            Image(systemName: category.icon).accessibilityHidden(true)
                            Text(category.title)
                        }
                        .accessibilityIdentifier("settings-category-heading")
                        .accessibilityAddTraits(.isHeader)
                    }
                }
            }
        #else
            self
        #endif
    }
}

struct AboutSettingsSection: View {
    var body: some View {
        UpdatesSection()
        ReportProblemLink()
        if let version = Bundle.main.infoDictionary?["CFBundleShortVersionString"] as? String {
            let format = NSLocalizedString("settings.version", comment: "")
            Text(verbatim: String(format: format, version))
                .font(.caption)
                .accessibilityIdentifier("settings-version")
        }
    }
}

struct ReportProblemLink: View {
    static let issueForm = URL(string: "https://github.com/abbat/dyapp/issues/new/choose")

    var body: some View {
        if let url = Self.issueForm {
            Link("about.reportProblem", destination: url)
                .accessibilityIdentifier("settings-report-problem")
                #if DEBUG && IOS_UI_FIXTURES
                    .modifier(ReportProblemURLEvidence())
                #endif
        }
    }
}

#if DEBUG && IOS_UI_FIXTURES
    private struct ReportProblemURLEvidence: ViewModifier {
        @State private var opened = ""

        func body(content: Content) -> some View {
            if ProcessInfo.processInfo.arguments.contains("--ui-test-report-problem") {
                content
                    .environment(
                        \.openURL,
                        OpenURLAction { url in
                            opened = url.absoluteString
                            return .handled
                        }
                    )
                    .accessibilityValue(Text(verbatim: opened))
            } else {
                content
            }
        }
    }
#endif

#if os(iOS)
    struct AppearanceSection: View {
        @Environment(\.openURL) private var openURL
        @AppStorage(AppAppearance.preferenceKey) private var appearance = AppAppearance.system

        var body: some View {
            Section {
                Picker("settings.appearance", selection: $appearance) {
                    ForEach(AppAppearance.allCases, id: \.self) { choice in
                        Text(choice.label)
                            .tag(choice)
                            .accessibilityIdentifier("appearance-\(choice.rawValue)")
                    }
                }
                .pickerStyle(.inline)
                .accessibilityValue(Text(appearance.label))
                .accessibilityIdentifier("settings-appearance")

                if let url = URL(string: UIApplication.openSettingsURLString) {
                    Button("settings.language") { openURL(url) }
                        .accessibilityIdentifier("settings-language")
                }
            }
        }
    }
#endif

#if os(iOS) && DEBUG && IOS_UI_FIXTURES
    struct SettingsTextSizeEvidence: ViewModifier {
        @Environment(\.sizeCategory) private var size
        var contentSize: ContentSizeCategory?

        func body(content: Content) -> some View {
            let arguments = ProcessInfo.processInfo.arguments
            if arguments.contains("--ui-test-persistence-notice")
                || arguments.contains("--ui-test-device-list-evidence")
                || arguments.contains("--ui-test-photo-policy-evidence")
                || arguments.contains("--ui-test-fail-withdraw")
            {
                content.accessibilityValue(
                    (contentSize ?? size) == .accessibilityMedium ? "accessibility-medium" : "")
            } else {
                content
            }
        }
    }
#endif

#if os(iOS)
    struct SettingsCollectionSheet<Content: View>: View {
        @Environment(\.sizeCategory) private var contentSize
        let title: LocalizedStringKey
        let backIdentifier: String
        @Binding var isPresented: Bool
        var busy = false
        @ViewBuilder let content: () -> Content

        var body: some View {
            // Match the iOS 15 navigation container used by the app shell.
            NavigationView {
                content()
                    .navigationTitle(title)
                    .toolbar {
                        ToolbarItem(placement: .cancellationAction) {
                            Button("settings.collection.close") { isPresented = false }
                                .disabled(busy)
                                .accessibilityIdentifier(backIdentifier)
                                #if DEBUG && IOS_UI_FIXTURES
                                    .modifier(SettingsTextSizeEvidence(contentSize: contentSize))
                                #endif
                        }
                    }
            }
            .navigationViewStyle(.stack)
            .interactiveDismissDisabled(busy)
        }
    }

    struct SettingsCollectionLabel: View {
        let title: LocalizedStringKey
        let count: Int?

        var body: some View {
            HStack {
                Text(title)
                Spacer()
                if let count {
                    CountBadge(count: count, style: .neutral)
                        .accessibilityIdentifier("settings-collection-count")
                        .accessibilityHidden(true)
                }
                Image(systemName: "chevron.forward").accessibilityHidden(true)
            }
            .contentShape(Rectangle())
            .accessibilityElement(children: .ignore)
            .accessibilityLabel(title)
            .accessibilityValue(count.map { String($0) } ?? "")
        }
    }
#endif
