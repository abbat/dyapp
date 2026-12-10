import SwiftUI

/// Shared Rust owns matching, counts and page bounds; this opening owns only input and navigation.
struct LocalCollectionView<Item, Row: View>: View {
    let owner: UUID
    let tag: String
    var refreshTitle: LocalizedStringKey = "privacy.views.refresh"
    let items: [Item]?
    let entry: (Item) -> LocalCollectionEntry
    let refresh: (() -> Void)?
    let row: (Item, Int) -> Row
    @Environment(\.dynamicTypeSize) private var textSize
    @State private var query = ""
    @State private var cursor: LocalCollectionCursor?

    var body: some View {
        Group {
            TextField("settings.collection.search", text: search)
                .accessibilityIdentifier("\(tag)-query")
            Button(refreshTitle) { refresh?() }
                .disabled(refresh == nil)
                .accessibilityIdentifier("\(tag)-refresh")
            if let items {
                let entries = items.map(entry)
                let indexed = Dictionary(items.map { (entry($0).target, $0) }) { first, _ in
                    first
                }
                let page = localCollectionPage(entries: entries, query: query, cursor: cursor)
                Text(
                    verbatim: String(
                        format: NSLocalizedString("settings.collection.count", comment: ""),
                        Int(page.matched), Int(page.total))
                )
                .accessibilityIdentifier("\(tag)-count")
                Text(
                    verbatim: String(
                        format: NSLocalizedString("settings.collection.page", comment: ""),
                        Int(page.number), Int(page.pages))
                )
                .accessibilityIdentifier("\(tag)-page")
                if textSize.isAccessibilitySize {
                    VStack(alignment: .leading) { pageButtons(page) }
                } else {
                    HStack { pageButtons(page) }
                }
                ForEach(Array(page.entries.enumerated()), id: \.element.target) { index, current in
                    if let item = indexed[current.target] {
                        row(item, index + 1)
                    }
                }
                if page.total > 0 && page.matched == 0 {
                    Text("settings.collection.empty").accessibilityIdentifier("\(tag)-empty")
                }
            }
        }
        .id(owner)
    }

    private var search: Binding<String> {
        Binding(
            get: { query },
            set: {
                query = $0; cursor = nil
            })
    }

    @ViewBuilder private func pageButtons(_ page: LocalCollectionPage) -> some View {
        Button("settings.collection.previous") { cursor = page.previous }
            .disabled(page.previous == nil)
            .accessibilityIdentifier("\(tag)-previous")
        Button("settings.collection.next") { cursor = page.next }
            .disabled(page.next == nil)
            .accessibilityIdentifier("\(tag)-next")
    }
}
