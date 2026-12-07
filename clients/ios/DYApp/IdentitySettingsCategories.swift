import SwiftUI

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
                        Text(category.title)
                        Spacer()
                        Image(systemName: "chevron.forward").accessibilityHidden(true)
                    }
                    .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                .accessibilityIdentifier(category.id)
            #else
                NavigationLink(destination: settingsDetail(category)) {
                    Text(category.title)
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
        func settingsBack(_ back: @escaping () -> Void) -> some View {
            Button(action: back) {
                Label("settings.title", systemImage: "chevron.backward")
            }
            .accessibilityIdentifier("settings-category-back")
        }
    #endif
}
