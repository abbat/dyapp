import SwiftUI

private extension LinkReviewField {
    var title: LocalizedStringKey {
        switch self {
        case .about: "profile.about"
        case .careerAmbition: "profile.field.career_ambition"
        case .drinking: "profile.field.drinking"
        case .employmentStatus: "profile.field.employment_status"
        case .maritalStatus: "profile.field.marital_status"
        case .orientation: "profile.field.orientation"
        case .pets: "profile.field.pets"
        case .rolePreference: "profile.field.role_preference"
        case .smoking: "profile.field.smoking"
        case .tattoos: "profile.field.tattoos"
        case .zodiac: "profile.field.zodiac"
        case .interests: "profile.interests"
        case .name: "profile.nameRow"
        case .seeking: "profile.seekingTitle"
        case .birth: "linkReview.field.birth"
        case .careerStage: "linkReview.field.careerStage"
        case .company: "linkReview.field.company"
        case .education: "linkReview.field.education"
        case .financialPhilosophy: "linkReview.field.financialPhilosophy"
        case .fitnessLevel: "linkReview.field.fitnessLevel"
        case .gender: "linkReview.field.gender"
        case .hasKids: "linkReview.field.hasKids"
        case .height: "linkReview.field.height"
        case .income: "linkReview.field.income"
        case .industry: "linkReview.field.industry"
        case .location: "linkReview.field.location"
        case .photos: "linkReview.field.photos"
        case .profession: "linkReview.field.profession"
        case .relationshipGoal: "linkReview.field.relationshipGoal"
        case .wantsMoreKids: "linkReview.field.wantsMoreKids"
        case .workLifeBalance: "linkReview.field.workLifeBalance"
        }
    }

    func displayValue(_ profile: LinkReviewProfile) -> String {
        let fields = profile.fields
        let value: String
        switch self {
        case .name: value = fields.name
        case .location: value = location(fields)
        case .income: value = range(profile.incomeFrom, profile.incomeTo)
        case .hasKids: value = flag(profile.hasKids)
        case .wantsMoreKids: value = flag(profile.wantsMoreKids)
        case .interests: value = profile.interests.joined(separator: ", ")
        case .photos: value = String(profile.photos.count)
        case .education: value = scale("education_level", profile.educationLevel)
        case .profession: value = profile.profession
        case .company: value = profile.company
        case .industry: value = profile.industry
        case .careerStage: value = profile.careerStage
        case .workLifeBalance: value = profile.workLifeBalance
        case .birth:
            value = [fields.birthYear, fields.birthMonth, fields.birthDay]
                .map { $0.map(String.init) ?? "\u{2014}" }.joined(separator: " / ")
        case .height: value = fields.height.map(String.init) ?? "\u{2014}"
        case .about: value = fields.about
        case .seeking:
            value = [
                flag(fields.notLooking),
                fields.seekingGenders.map { scale("gender", $0) }.joined(separator: ", "),
                range(fields.seekingAgeFrom, fields.seekingAgeTo),
            ].joined(separator: " / ")
        case .gender: value = scale("gender", fields.gender)
        case .orientation: value = scale("orientation", fields.orientation)
        case .relationshipGoal: value = scale("relationship_goal", fields.relationshipGoal)
        case .rolePreference: value = scale("role_preference", fields.rolePreference)
        case .careerAmbition: value = scale("career_ambition", fields.careerAmbition)
        case .financialPhilosophy: value = scale("financial_philosophy", fields.financialPhilosophy)
        case .employmentStatus: value = scale("employment_status", fields.employmentStatus)
        case .fitnessLevel: value = scale("fitness_level", fields.fitnessLevel)
        case .zodiac: value = scale("zodiac", fields.zodiac)
        case .smoking: value = scale("smoking", fields.smoking)
        case .drinking: value = scale("drinking", fields.drinking)
        case .tattoos: value = scale("tattoos", fields.tattoos)
        case .maritalStatus: value = scale("marital_status", fields.maritalStatus)
        case .pets: value = scale("pets", fields.pets)
        }
        return value.isEmpty ? "\u{2014}" : value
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
    @State private var failed = false
    @State private var needsRefresh = false
    @State private var refused = false
    @State private var opening = UUID()

    var body: some View {
        let fields = snapshot.differences
        VStack(alignment: .leading, spacing: 12) {
            Text("linkReview.intro")
            if needsRefresh {
                Button("linkReview.refresh", action: refresh)
                    .accessibilityIdentifier("link-review-refresh")
            } else if refused {
                Text("linkReview.authority")
                    .accessibilityIdentifier("link-review-refused")
            } else if !saved && !fields.isEmpty {
                ForEach(fields, id: \.self) { field in
                    comparison(field, snapshot: snapshot)
                }
                Button("linkReview.preview") { showPreview(fields) }
                    .disabled(busy || choices.count != fields.count)
                    .accessibilityIdentifier("link-review-preview")
                if let preview {
                    Text("linkReview.previewTitle").font(.headline)
                    ForEach(fields, id: \.self) { field in
                        LabeledContent {
                            Text(verbatim: field.displayValue(preview))
                        } label: {
                            Text(field.title)
                        }
                    }
                    Button("linkReview.save") { save(fields) }
                        .disabled(busy)
                        .accessibilityIdentifier("link-review-save")
                }
            } else {
                if fields.isEmpty && !saved { Text("linkReview.equal") }
                Text("linkReview.noPublish")
                Button("linkReview.resume", action: resume)
                    .disabled(busy)
                    .accessibilityIdentifier("link-review-resume")
            }
            if busy { ProgressView() }
            if failed {
                Text("devices.uncertain").accessibilityIdentifier("link-review-error")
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
            failed = false
        } label: {
            HStack(alignment: .top) {
                Image(systemName: choices[field] == source ? "largecircle.fill.circle" : "circle")
                    .accessibilityHidden(true)
                VStack(alignment: .leading) {
                    Text(source == .local ? "linkReview.local" : "linkReview.remote")
                    Text(verbatim: field.displayValue(profile))
                }
            }
        }
        .disabled(busy)
        .accessibilityIdentifier("link-review-\(field)-\(source)")
        .accessibilityAddTraits(choices[field] == source ? .isSelected : [])
    }

    private func decisions(_ fields: [LinkReviewField]) -> [LinkReviewChoice] {
        fields.compactMap { field in
            choices[field].map { LinkReviewChoice(field: field, source: $0) }
        }
    }

    private func showPreview(_ fields: [LinkReviewField]) {
        do {
            preview = try review.preview(choices: decisions(fields))
            failed = false
        } catch {
            preview = nil
            failed = true
        }
    }

    private func save(_ fields: [LinkReviewField]) {
        guard preview != nil else { return }
        let submitted = decisions(fields)
        let handle = review
        perform({ _ = try handle.confirm(choices: submitted) }) { saved = true }
    }

    private func resume() {
        let handle = review
        perform({ _ = try handle.resumeLink() }, success: completed)
    }

    private func perform(
        _ work: @escaping @Sendable () throws -> Void, success: @escaping () -> Void
    ) {
        guard !busy else { return }
        let ticket = opening
        busy = true
        failed = false
        Task {
            let result = await IdentityIO.performBlocking { Result { try work() } }
            guard opening == ticket else { return }
            busy = false
            switch result {
            case .success: success()
            case .failure(let error):
                switch error as? LinkReviewError {
                case .ReviewRequired: needsRefresh = true
                case .PrivateStateReviewRequired, .EnrollmentAuthorizationRequired,
                    .Revoked, .DeviceNotListed:
                    refused = true
                default: failed = true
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
