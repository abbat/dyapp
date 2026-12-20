import SwiftUI

struct PrivacyManualLink: View {
    #if DEBUG && IOS_UI_FIXTURES
        @State private var opened: [String] = []
    #endif

    @ViewBuilder var body: some View {
        let isRussian = Bundle.main.preferredLocalizations.first == "ru"
        let manual = isRussian ? "privacy.ru.md" : "privacy.md"
        let guide = "https://github.com/abbat/dyapp/blob/main/docs/manuals/\(manual)"
        if let url = URL(string: guide) {
            let link = Link("privacy.manual", destination: url)
                .accessibilityIdentifier("settings-privacy-manual")
            #if DEBUG && IOS_UI_FIXTURES
                if ProcessInfo.processInfo.arguments.contains("--ui-test-privacy-manual") {
                    link
                        .environment(
                            \.openURL,
                            OpenURLAction { url in
                                opened.append(url.absoluteString)
                                return .handled
                            }
                        )
                        .accessibilityValue(Text(verbatim: opened.joined(separator: "\n")))
                } else {
                    link
                }
            #else
                link
            #endif
        }
    }
}
