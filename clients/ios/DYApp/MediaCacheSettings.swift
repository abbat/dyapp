import SwiftUI

#if DEBUG && IOS_UI_FIXTURES
    private struct PhotoPolicyEvidence: ViewModifier {
        let sizeCategory: ContentSizeCategory

        func body(content: Content) -> some View {
            if ProcessInfo.processInfo.arguments.contains("--ui-test-photo-policy-evidence") {
                content.accessibilityValue(
                    sizeCategory == .accessibilityMedium ? "accessibility-medium" : "")
            } else {
                content
            }
        }
    }
#endif

struct PhotoDownloadSection: View {
    @ObservedObject var feed: ChatFeed
    #if DEBUG && IOS_UI_FIXTURES
        @Environment(\.sizeCategory) private var sizeCategory
    #endif
    @State private var mode: ChatPhotoDownload?
    @State private var busy = false
    @State private var failed = false

    var body: some View {
        Section {
            Text("photos.mode").font(.caption).accessibilityIdentifier("photo-download-section")
            if let mode {
                policyAction(.byNetwork, selected: mode, id: "photo-policy-by-network")
                policyAction(.always, selected: mode, id: "photo-policy-always")
                policyAction(.onTap, selected: mode, id: "photo-policy-on-tap")
                Text("photos.retention")
                    .font(.caption)
                    .fixedSize(horizontal: false, vertical: true)
                    .accessibilityLabel(Text("photos.retention"))
                    .accessibilityIdentifier("photo-retention-note")
            } else if failed {
                Text("photos.preferenceFailed").font(.caption)
                Button("search.retry") { Task { await load() } }.disabled(busy)
            } else {
                ProgressView("settings.loading").accessibilityIdentifier("photo-download-loading")
            }
        }
        .task(id: feed.owner) { await load() }
    }

    private func load() async {
        (mode, failed) = (nil, false)
        guard let context = feed.context else { return }
        let result = await feed.call(context) { try $0.photoDownload() }
        guard !Task.isCancelled, feed.isCurrent(context) else { return }
        apply(result)
    }

    private func policyAction(
        _ choice: ChatPhotoDownload, selected: ChatPhotoDownload, id: String
    ) -> some View {
        Button {
            if choice != selected { save(choice) }
        } label: {
            if choice == selected {
                Label(policyLabel(choice), systemImage: "checkmark")
            } else {
                Text(policyLabel(choice))
            }
        }
        .foregroundStyle(Color.indigo)
        .disabled(busy)
        .accessibilityIdentifier(id)
        .accessibilityAddTraits(choice == selected ? .isSelected : [])
        #if DEBUG && IOS_UI_FIXTURES
            .modifier(PhotoPolicyEvidence(sizeCategory: sizeCategory))
        #endif
    }

    private func policyLabel(_ mode: ChatPhotoDownload) -> LocalizedStringKey {
        switch mode {
        case .byNetwork:
            return "photos.byNetwork"

        case .always:
            return "photos.always"

        case .onTap:
            return "photos.onTap"
        }
    }

    private func save(_ value: ChatPhotoDownload) {
        guard !busy, let context = feed.context else { return }
        busy = true
        Task {
            let result = await feed.call(context) {
                try $0.setPhotoDownload(mode: value)
                return try $0.photoDownload()
            }
            busy = false
            guard feed.isCurrent(context) else { return }
            apply(result)
            await feed.read()
        }
    }

    private func apply(_ result: Result<ChatPhotoDownload, Error>) {
        switch result {
        case let .success(value):
            mode = value
            failed = false

        case .failure:
            mode = nil
            failed = true
        }
    }
}

@MainActor
struct MediaCacheSettings: View {
    struct Confirmation {
        let edit: ChatMediaCacheEdit
        let context: ChatFeed.Context

        var confirmationLabel: LocalizedStringKey {
            if case .clear = edit { return "cache.clear" }
            return "cache.confirm"
        }

        @MainActor
        func admittedContext(in feed: ChatFeed) -> ChatFeed.Context? {
            feed.isCurrent(context) ? context : nil
        }
    }

    @ObservedObject var feed: ChatFeed
    @Environment(\.sizeCategory) private var sizeCategory
    @State private var settings: ChatMediaCacheSettings?
    @State private var draft = ""
    @State private var busy = true
    @State private var failed = false
    @State private var invalid = false
    @State private var pending: Confirmation?
    #if DEBUG && IOS_UI_FIXTURES
        @State private var failNextRead = ProcessInfo.processInfo.arguments.contains(
            "--ui-test-media-cache-failures")
        @State private var failNextEdit = ProcessInfo.processInfo.arguments.contains(
            "--ui-test-media-cache-failures")
    #endif
    @FocusState private var budgetFocused: Bool

    var body: some View {
        Section {
            if let settings {
                controls(settings).disabled(busy || failed || pending != nil)
            }
            if busy { ProgressView("cache.loading") }
            if failed {
                if settings == nil {
                    Text("cache.failed").accessibilityIdentifier("media-cache-failure")
                    Button("cache.retry") { Task { await load() } }
                        .disabled(busy).accessibilityIdentifier("media-cache-retry")
                } else {
                    Text("cache.refreshFailed").accessibilityIdentifier("media-cache-failure")
                    Button("cache.refresh") { Task { await load() } }
                        .disabled(busy).accessibilityIdentifier("media-cache-refresh")
                }
            }
        } header: {
            Text("cache.title")
                .font(.caption)
                .foregroundStyle(Color.primary)
                .fixedSize(horizontal: false, vertical: true)
                .background(Color(.systemGroupedBackground))
        }
        .task {
            if settings == nil && !failed { await load() }
        }
        .alert("cache.confirm.title", isPresented: confirming, presenting: pending) { request in
            Button(request.confirmationLabel, role: .destructive) {
                if let context = request.admittedContext(in: feed) {
                    change(request.edit, confirmed: true, context: context)
                }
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
            retentionControl(settings)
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
            .foregroundStyle(Color.primary)
            .fixedSize(horizontal: false, vertical: true)
            .background(Color(.systemGroupedBackground))
            .accessibilityIdentifier("media-cache-saved-limit")
            if invalid { Text("cache.invalid").font(.caption) }
            Button {
                change(.budget(mib: draft))
            } label: {
                Text("cache.save").font(.body).fixedSize(horizontal: false, vertical: true)
            }
            .foregroundStyle(Color.indigo)
            .accessibilityIdentifier("media-cache-save")
            Button(role: .destructive) {
                change(.clear)
            } label: {
                Text("cache.clear").font(.body).fixedSize(horizontal: false, vertical: true)
            }
            .foregroundStyle(Color.primary)
            .accessibilityIdentifier("media-cache-clear")
            Text(verbatim: formatted("cache.usage", String(settings.state.usedBytes)))
                .accessibilityIdentifier("media-cache-usage")
            Text("cache.hint").font(.caption)
                .accessibilityIdentifier("media-cache-hint")
        }
    }

    @ViewBuilder
    private func retentionControl(_ settings: ChatMediaCacheSettings) -> some View {
        let enabled = Binding(
            get: { settings.state.enabled },
            set: { change(.retention(enabled: $0)) }
        )
        let label = Text("cache.keep").font(.body).fixedSize(horizontal: false, vertical: true)
        let control = Toggle(isOn: enabled) { label }
            .accessibilityLabel(Text("cache.keep"))
            .accessibilityIdentifier("media-cache-retention")
        #if os(iOS)
            if #available(iOS 16.0, *) {
                adaptiveRetention(label, switchControl: control.labelsHidden(), enabled: enabled)
            } else {
                legacyRetention(label, switchControl: control)
            }
        #else
            legacyRetention(label, switchControl: control)
        #endif
    }

    #if os(iOS)
        @available(iOS 16.0, *)
        private func adaptiveRetention(
            _ label: some View, switchControl: some View, enabled: Binding<Bool>
        ) -> some View {
            let stacked = sizeCategory.isAccessibilityCategory
            let layout =
                stacked
                ? AnyLayout(VStackLayout(alignment: .leading, spacing: DesignSpacing.compact))
                : AnyLayout(HStackLayout(spacing: DesignSpacing.compact))
            return layout {
                if stacked {
                    label
                        .frame(maxWidth: .infinity, alignment: .leading)
                        .accessibilityHidden(true)
                } else {
                    Button {
                        enabled.wrappedValue.toggle()
                    } label: {
                        label
                            .frame(maxWidth: .infinity, alignment: .leading)
                            .contentShape(Rectangle())
                    }
                    .buttonStyle(.plain)
                    .accessibilityHidden(true)
                }
                switchControl
            }
        }
    #endif

    @ViewBuilder
    private func legacyRetention(_ label: some View, switchControl: some View) -> some View {
        if sizeCategory.isAccessibilityCategory {
            VStack(alignment: .leading, spacing: DesignSpacing.compact) {
                label.accessibilityHidden(true)
                switchControl.labelsHidden()
            }
        } else {
            switchControl
        }
    }

    private func load() async {
        guard let context = feed.context else {
            busy = false
            failed = true
            return
        }
        busy = true
        #if DEBUG && IOS_UI_FIXTURES
            let fail = failNextRead
            failNextRead = false
        #endif
        let result = await feed.call(context) { session in
            #if DEBUG && IOS_UI_FIXTURES
                if fail { throw ChatMediaCacheError.Failed(reason: "UI test cache failure") }
            #endif
            return try session.mediaCacheSettings()
        }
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
        #if DEBUG && IOS_UI_FIXTURES
            let fail = failNextEdit
            failNextEdit = false
        #endif
        Task {
            let result = await feed.call(context) { session in
                #if DEBUG && IOS_UI_FIXTURES
                    if fail { throw ChatMediaCacheError.Failed(reason: "UI test cache failure") }
                #endif
                return try session.changeMediaCache(edit: edit, confirmed: confirmed)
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
