import SwiftUI

@MainActor
struct MediaCacheSettings: View {
    private struct Confirmation {
        let edit: ChatMediaCacheEdit
        let context: ChatFeed.Context
    }

    @ObservedObject var feed: ChatFeed
    @State private var settings: ChatMediaCacheSettings?
    @State private var draft = ""
    @State private var busy = true
    @State private var failed = false
    @State private var invalid = false
    @State private var pending: Confirmation?
    @FocusState private var budgetFocused: Bool

    var body: some View {
        Section("cache.title") {
            if let settings {
                controls(settings).disabled(busy || failed || pending != nil)
            }
            if busy { ProgressView("cache.loading") }
            if failed {
                Text("cache.failed")
                if settings == nil {
                    Button("cache.retry") { Task { await load() } }.disabled(busy)
                } else {
                    Button("cache.refresh") { Task { await load() } }.disabled(busy)
                }
            }
        }
        .task {
            if settings == nil && !failed { await load() }
        }
        .alert("cache.confirm.title", isPresented: confirming, presenting: pending) { request in
            Button("cache.confirm", role: .destructive) {
                change(request.edit, confirmed: true, context: request.context)
            }
            Button("search.cancel", role: .cancel) {}
        } message: { request in
            Text(verbatim: formatted("cache.confirm.body", actionText(request.edit)))
        }
    }

    private var confirming: Binding<Bool> {
        Binding(get: { pending != nil }, set: { if !$0 { pending = nil } })
    }

    private func controls(_ settings: ChatMediaCacheSettings) -> some View {
        Group {
            Toggle(
                "cache.keep",
                isOn: Binding(
                    get: { settings.state.enabled },
                    set: { change(.retention(enabled: $0)) }
                )
            )
            .accessibilityIdentifier("media-cache-retention")
            TextField("cache.limit", text: $draft)
                .focused($budgetFocused)
                .submitLabel(.done)
                .onSubmit { budgetFocused = false }
                .accessibilityIdentifier("media-cache-budget")
            Text(
                verbatim: formatted(
                    "cache.saved.limit", settings.limitMib, settings.minMib, settings.maxMib
                )
            )
            .font(.caption)
            .accessibilityIdentifier("media-cache-saved-limit")
            if invalid { Text("cache.invalid").font(.caption) }
            Button("cache.save") { change(.budget(mib: draft)) }
                .accessibilityIdentifier("media-cache-save")
            Text(verbatim: formatted("cache.usage", String(settings.state.usedBytes)))
                .accessibilityIdentifier("media-cache-usage")
            Text("cache.hint").font(.caption)
            Button("cache.clear", role: .destructive) { change(.clear) }
                .accessibilityIdentifier("media-cache-clear")
        }
    }

    private func load() async {
        guard let context = feed.context else {
            busy = false
            failed = true
            return
        }
        busy = true
        let result = await feed.call(context) { try $0.mediaCacheSettings() }
        guard !Task.isCancelled, feed.isCurrent(context) else { return }
        busy = false
        switch result {
        case let .success(value):
            draft = value.limitMib
            settings = value
            failed = false
            invalid = false

        case .failure:
            failed = true
        }
    }

    private func change(
        _ edit: ChatMediaCacheEdit, confirmed: Bool = false,
        context captured: ChatFeed.Context? = nil
    ) {
        guard !busy, !failed, let context = captured ?? feed.context, feed.isCurrent(context)
        else { return }
        busy = true
        invalid = false
        pending = nil
        Task {
            let result = await feed.call(context) {
                try $0.changeMediaCache(edit: edit, confirmed: confirmed)
            }
            guard feed.isCurrent(context) else { return }
            busy = false
            switch result {
            case let .success(value):
                settings = value.settings
                if value.confirmationRequired {
                    pending = Confirmation(edit: edit, context: context)
                } else if case .budget = edit {
                    draft = value.settings.limitMib
                }

            case .failure(ChatMediaCacheError.InvalidLimit):
                invalid = true

            case .failure:
                failed = true
            }
        }
    }

    private func actionText(_ edit: ChatMediaCacheEdit) -> String {
        switch edit {
        case let .retention(enabled):
            formatted(enabled ? "cache.enable.request" : "cache.disable.request")

        case let .budget(mib):
            formatted("cache.budget.request", mib)

        case .clear:
            formatted("cache.clear")
        }
    }

    private func formatted(_ key: String, _ arguments: CVarArg...) -> String {
        String(format: NSLocalizedString(key, comment: ""), arguments: arguments)
    }
}
