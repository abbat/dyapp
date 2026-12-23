import SwiftUI

enum LinkAdoptionRefusal: String {
    case refresh = "linkReview.reviewRequired"
    case privateState = "linkReview.privateState"
    case enrollment = "linkReview.enrollment"
    case revoked = "linkReview.revoked"
    case deviceNotListed = "linkReview.deviceNotListed"

    var allowsRefresh: Bool { self == .refresh }

    init?(_ error: Error) {
        switch error as? LinkReviewError {
        case .ReviewRequired:
            self = .refresh

        case .PrivateStateReviewRequired:
            self = .privateState

        case .EnrollmentAuthorizationRequired:
            self = .enrollment

        case .Revoked:
            self = .revoked

        case .DeviceNotListed:
            self = .deviceNotListed

        default:
            return nil
        }
    }
}

private extension LinkReviewField {
    var title: LocalizedStringKey {
        let labels: [LinkReviewField: LocalizedStringKey] = [
            .about: "profile.about",
            .careerAmbition: "profile.field.career_ambition",
            .drinking: "profile.field.drinking",
            .employmentStatus: "profile.field.employment_status",
            .maritalStatus: "profile.field.marital_status",
            .orientation: "profile.field.orientation",
            .pets: "profile.field.pets",
            .rolePreference: "profile.field.role_preference",
            .smoking: "profile.field.smoking",
            .tattoos: "profile.field.tattoos",
            .zodiac: "profile.field.zodiac",
            .interests: "profile.interests",
            .name: "profile.nameRow",
            .seeking: "profile.seekingTitle",
            .birth: "linkReview.field.birth",
            .careerStage: "linkReview.field.careerStage",
            .company: "linkReview.field.company",
            .education: "linkReview.field.education",
            .financialPhilosophy: "linkReview.field.financialPhilosophy",
            .fitnessLevel: "linkReview.field.fitnessLevel",
            .gender: "linkReview.field.gender",
            .hasKids: "linkReview.field.hasKids",
            .height: "linkReview.field.height",
            .income: "linkReview.field.income",
            .industry: "linkReview.field.industry",
            .location: "linkReview.field.location",
            .photos: "linkReview.field.photos",
            .profession: "linkReview.field.profession",
            .relationshipGoal: "linkReview.field.relationshipGoal",
            .wantsMoreKids: "linkReview.field.wantsMoreKids",
            .workLifeBalance: "linkReview.field.workLifeBalance",
        ]
        return labels[self] ?? "profile.nameRow"
    }

    func displayValue(_ profile: LinkReviewProfile) -> String {
        let fields = profile.fields
        let values: [LinkReviewField: String] = [
            .name: fields.name,
            .location: location(fields),
            .income: range(profile.incomeFrom, profile.incomeTo),
            .hasKids: flag(profile.hasKids),
            .wantsMoreKids: flag(profile.wantsMoreKids),
            .interests: profile.interests.joined(separator: ", "),
            .photos: String(profile.photos.count),
            .education: scale("education_level", profile.educationLevel),
            .profession: profile.profession,
            .company: profile.company,
            .industry: profile.industry,
            .careerStage: profile.careerStage,
            .workLifeBalance: profile.workLifeBalance,
            .birth: [fields.birthYear, fields.birthMonth, fields.birthDay]
                .map { $0.map(String.init) ?? "\u{2014}" }.joined(separator: " / "),
            .height: fields.height.map(String.init) ?? "\u{2014}",
            .about: fields.about,
            .seeking: [
                flag(fields.notLooking),
                fields.seekingGenders.map { scale("gender", $0) }.joined(separator: ", "),
                range(fields.seekingAgeFrom, fields.seekingAgeTo),
            ].joined(separator: " / "),
            .gender: scale("gender", fields.gender),
            .orientation: scale("orientation", fields.orientation),
            .relationshipGoal: scale("relationship_goal", fields.relationshipGoal),
            .rolePreference: scale("role_preference", fields.rolePreference),
            .careerAmbition: scale("career_ambition", fields.careerAmbition),
            .financialPhilosophy: scale("financial_philosophy", fields.financialPhilosophy),
            .employmentStatus: scale("employment_status", fields.employmentStatus),
            .fitnessLevel: scale("fitness_level", fields.fitnessLevel),
            .zodiac: scale("zodiac", fields.zodiac),
            .smoking: scale("smoking", fields.smoking),
            .drinking: scale("drinking", fields.drinking),
            .tattoos: scale("tattoos", fields.tattoos),
            .maritalStatus: scale("marital_status", fields.maritalStatus),
            .pets: scale("pets", fields.pets),
        ]
        guard let value = values[self], !value.isEmpty else { return "\u{2014}" }
        return value
    }

    func scale(_ key: String, _ code: UInt32) -> String {
        guard code != 0 else { return "\u{2014}" }
        guard
            let choice = profileScales().first(where: { $0.key == key })?.choices.first(
                where: { $0.code == code })
        else { return String(code) }
        return String(localized: String.LocalizationValue("profile.value.\(key).\(choice.key)"))
    }

    func location(_ fields: PublicProfileDraft) -> String {
        let country = fields.country.isEmpty ? "\u{2014}" : countryName(fields.country)
        let place =
            UInt32(fields.place).flatMap {
                placeName(country: fields.country, id: $0, lang: placeLang())
            }.map(placeLabel) ?? fields.place
        return [country, place.isEmpty ? "\u{2014}" : place].joined(separator: " / ")
    }

    func flag(_ value: Bool?) -> String {
        guard let value else { return "\u{2014}" }
        return value ? String(localized: "linkReview.yes") : String(localized: "linkReview.no")
    }

    func range<T: BinaryInteger>(_ from: T?, _ to: T?) -> String {
        [from, to].map { $0.map(String.init) ?? "\u{2014}" }.joined(separator: " / ")
    }
}


@MainActor
struct LinkAdoptionControls: View {
    let review: ProfileAdoptionReview
    let snapshot: LinkReviewSnapshot
    let refresh: () -> Void
    let dismiss: () -> Void
    let completed: () -> Void
    @State private var choices: [LinkReviewField: LinkReviewSource] = [:]
    @State private var preview: LinkReviewProfile?
    @State private var saved = false
    @State private var busy = false
    @State private var failure: LocalizedStringKey?
    @State private var refusal: LinkAdoptionRefusal?
    @State private var opening = UUID()

    var body: some View {
        let fields = snapshot.differences
        VStack(alignment: .leading, spacing: DesignSpacing.regular) {
            Text("linkReview.intro")
                .fixedSize(horizontal: false, vertical: true)
                .accessibilityIdentifier("link-review-intro")
            if let refusal {
                Text(LocalizedStringKey(refusal.rawValue))
                    .fixedSize(horizontal: false, vertical: true)
                    .accessibilityIdentifier("link-review-refused")
                if refusal.allowsRefresh {
                    Button("linkReview.refresh", action: refresh)
                        .accessibilityIdentifier("link-review-refresh")
                }
            } else if !saved && !fields.isEmpty {
                ForEach(fields, id: \.self) { field in
                    comparison(field, snapshot: snapshot)
                }
                Button {
                    showPreview(fields)
                } label: {
                    Text("linkReview.preview").fixedSize(horizontal: false, vertical: true)
                }
                .disabled(busy || choices.count != fields.count)
                .accessibilityIdentifier("link-review-preview")
                if let preview {
                    Text("linkReview.previewTitle").font(.headline)
                        .accessibilityAddTraits(.isHeader)
                        .accessibilityIdentifier("link-review-preview-ready")
                    ForEach(fields, id: \.self) { field in
                        VStack(alignment: .leading) {
                            Text(field.title).font(.headline)
                            Text(verbatim: field.displayValue(preview))
                        }
                        .accessibilityElement(children: .combine)
                    }
                    Button {
                        save(fields)
                    } label: {
                        Text("linkReview.save").fixedSize(horizontal: false, vertical: true)
                    }
                    .disabled(busy)
                    .accessibilityIdentifier("link-review-save")
                    #if os(iOS) && DEBUG && IOS_UI_FIXTURES
                        .modifier(SettingsTextSizeEvidence())
                    #endif
                }
            } else {
                if fields.isEmpty && !saved { Text("linkReview.equal") }
                Text("linkReview.noPublish")
                    .fixedSize(horizontal: false, vertical: true)
                    .accessibilityIdentifier("link-review-resume-ready")
                Button(action: resume) {
                    Text("linkReview.resume")
                        .fixedSize(horizontal: false, vertical: true)
                }
                .disabled(busy)
                .accessibilityIdentifier("link-review-resume")
                #if os(iOS) && DEBUG && IOS_UI_FIXTURES
                    .modifier(SettingsTextSizeEvidence())
                #endif
            }
            if busy { ProgressView() }
            if let failure {
                Text(failure).accessibilityIdentifier("link-review-error")
            }
            Button("search.cancel", action: dismiss)
                .disabled(busy)
                .accessibilityIdentifier("link-review-close")
        }
        .onDisappear { opening = UUID() }
    }

    private func comparison(_ field: LinkReviewField, snapshot: LinkReviewSnapshot) -> some View {
        VStack(alignment: .leading) {
            Text(field.title).font(.headline)
                .accessibilityAddTraits(.isHeader)
            option(.local, field: field, profile: snapshot.local)
            if field == .photos {
                photoRows(.local, count: snapshot.local.photos.count)
            }
            option(.remote, field: field, profile: snapshot.remote)
            if field == .photos {
                photoRows(.remote, count: snapshot.remote.photos.count)
            }
        }
    }

    private func photoRows(_ source: LinkReviewSource, count: Int) -> some View {
        ForEach(0..<count, id: \.self) { index in
            LinkAdoptionPhoto(review: review, source: source, index: UInt32(index))
        }
    }

    private func option(
        _ source: LinkReviewSource, field: LinkReviewField, profile: LinkReviewProfile
    ) -> some View {
        Button {
            choices[field] = source
            preview = nil
            failure = nil
        } label: {
            HStack(alignment: .top) {
                Image(systemName: choices[field] == source ? "largecircle.fill.circle" : "circle")
                    .accessibilityHidden(true)
                VStack(alignment: .leading) {
                    Text(source == .local ? "linkReview.local" : "linkReview.remote")
                    Text(verbatim: field.displayValue(profile))
                }
                .lineLimit(nil)
                .fixedSize(horizontal: false, vertical: true)
            }
        }
        .disabled(busy)
        .accessibilityIdentifier("link-review-\(field)-\(source)")
        .accessibilityAddTraits(choices[field] == source ? .isSelected : [])
        #if os(iOS) && DEBUG && IOS_UI_FIXTURES
            .modifier(SettingsTextSizeEvidence())
        #endif
    }

    private func decisions(_ fields: [LinkReviewField]) -> [LinkReviewChoice] {
        fields.compactMap { field in
            choices[field].map { LinkReviewChoice(field: field, source: $0) }
        }
    }

    private func showPreview(_ fields: [LinkReviewField]) {
        do {
            preview = try review.preview(choices: decisions(fields))
            failure = nil
        } catch {
            preview = nil
            failure = "linkReview.previewFailed"
        }
    }

    private func save(_ fields: [LinkReviewField]) {
        guard preview != nil else { return }
        let submitted = decisions(fields)
        let handle = review
        let confirm: @Sendable () throws -> Void = {
            #if IOS_UI_FIXTURES
                if ProcessInfo.processInfo.arguments.contains("--ui-test-link-revoked-review") {
                    throw LinkReviewError.Revoked
                }
            #endif
            _ = try handle.confirm(choices: submitted)
        }
        perform(confirm, success: { saved = true }, failureKey: "linkReview.saveFailed")
    }

    private func resume() {
        let handle = review
        perform(
            { _ = try handle.resumeLink() }, success: completed,
            failureKey: "linkReview.resumeFailed")
    }

    private func perform(
        _ work: @escaping @Sendable () throws -> Void, success: @escaping () -> Void,
        failureKey: LocalizedStringKey
    ) {
        guard !busy else { return }
        let ticket = opening
        busy = true
        failure = nil
        Task {
            let result = await IdentityIO.performBlocking { Result { try work() } }
            guard opening == ticket else { return }
            busy = false
            switch result {
            case .success:
                success()

            case .failure(let error):
                if let reason = LinkAdoptionRefusal(error) {
                    refusal = reason
                } else {
                    failure = failureKey
                }
            }
        }
    }
}

@MainActor
private struct LinkAdoptionPhoto: View {
    let review: ProfileAdoptionReview
    let source: LinkReviewSource
    let index: UInt32
    @State private var photo: Rgba?
    @State private var failed = false
    @State private var attempt = 0

    var body: some View {
        Group {
            if let photo, let image = previewImage(photo) {
                image.resizable().scaledToFit().frame(maxHeight: 120)
                    .accessibilityLabel(Text("linkReview.field.photos"))
            } else if failed {
                Button("linkReview.photoRetry") { attempt += 1 }
            } else {
                ProgressView()
            }
        }
        .task(id: attempt) {
            failed = false
            let handle = review
            let source = source
            let index = index
            let result = await IdentityIO.performBlocking {
                try? handle.photoThumbnail(source: source, index: index)
            }
            guard !Task.isCancelled else { return }
            photo = result
            failed = result.flatMap(previewImage) == nil
        }
    }
}
