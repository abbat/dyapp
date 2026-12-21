@testable import DYApp
import Foundation
import XCTest

private extension ProfileDraftStore {
    func writeLegacyFixture(_ values: [String: UInt32]) throws {
        try JSONEncoder().encode(values).write(to: file, options: .atomic)
    }
}

final class ProfileDraftStoreTests: XCTestCase {
    func testRustImportKeepsLegacyJSONAndPrefersClientDatabase() throws {
        let root = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        try FileManager.default.createDirectory(at: root, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: root) }
        let slots = IdentitySlotStore(root: root, legacyStore: .forSlot(UUID()))
        let first = try slots.create()
        let candidate = IdentityCandidate(location: .slot(first.slot.id), state: .ready)
        let old = root.appendingPathComponent("profile-draft-\(first.peerId).json")
        try JSONEncoder().encode(["gender": UInt32(1), "birthMonth": 2, "birthDay": 29]).write(
            to: old)
        let store = ProfileRustDraftStore(
            root: root, candidate: candidate, peerId: first.peerId,
            key: try slots.open(candidate.location))
        let imported = ProfileDraft(values: ["gender": 1, "birthMonth": 2, "birthDay": 29])
        XCTAssertEqual(try store.load(), imported)
        XCTAssertTrue(FileManager.default.fileExists(atPath: old.path))
        XCTAssertTrue(
            FileManager.default.fileExists(
                atPath:
                    RustBridge.networkDirectory(root: root, candidate: candidate)
                    .appendingPathComponent("client.db").path))

        let legacy = ProfileDraftStore(root: root, candidate: candidate, peerId: first.peerId)
        try legacy.writeLegacyFixture(["gender": 2])
        XCTAssertEqual(try store.load(), imported)
        try store.save(ProfileDraft(values: ["gender": 3]))
        XCTAssertEqual(try store.load(), ProfileDraft(values: ["gender": 3]))
        XCTAssertTrue(FileManager.default.fileExists(atPath: old.path))
        let goal = ProfileDraft(values: ["gender": 3, "relationship_goal": 1])
        try store.save(goal)
        XCTAssertEqual(try store.load(), goal)
        try store.save(ProfileDraft(values: ["gender": 3]))

        let second = try slots.create()
        let otherCandidate = IdentityCandidate(location: .slot(second.slot.id), state: .ready)
        let other = ProfileRustDraftStore(
            root: root, candidate: otherCandidate, peerId: second.peerId,
            key: try slots.open(otherCandidate.location))
        XCTAssertNil(try other.load())
        try other.save(ProfileDraft())
        XCTAssertEqual(try other.load(), ProfileDraft())
        XCTAssertEqual(try store.load(), ProfileDraft(values: ["gender": 3]))

        // Berlin is GeoNames 2950159; it round-trips only with its own country.
        let berlin = ProfileDraft(values: [ProfileDraft.placeKey: 2_950_159], country: "DE")
        try store.save(berlin)
        XCTAssertEqual(try store.load(), berlin)
        XCTAssertThrowsError(try store.save(ProfileDraft(values: berlin.values, country: "FR")))
        XCTAssertThrowsError(try store.save(ProfileDraft(values: berlin.values)))
        XCTAssertThrowsError(try store.save(ProfileDraft(country: "XX")))
        XCTAssertEqual(try store.load(), berlin)
    }

    /// A scale save once dropped these fields because the record never passed them to the core.
    func testTypedFieldsRoundTripAndRefusalsKeepTheSavedDraft() throws {
        let root = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        try FileManager.default.createDirectory(at: root, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: root) }
        let slots = IdentitySlotStore(root: root, legacyStore: .forSlot(UUID()))
        let slot = try slots.create()
        let candidate = IdentityCandidate(location: .slot(slot.slot.id), state: .ready)
        let store = ProfileRustDraftStore(
            root: root, candidate: candidate, peerId: slot.peerId,
            key: try slots.open(candidate.location))

        var saved = ProfileDraft(
            values: ["gender": 1], name: "Ann", height: 170, about: "Plain",
            seeking: ProfileSeeking(genders: [1, 2], ageFrom: 25, ageTo: 40))
        try store.save(saved)
        XCTAssertEqual(try store.load(), saved)

        saved.interests = ["music"]
        try store.save(saved)
        var unrelatedEdit = saved
        unrelatedEdit.interests = nil
        unrelatedEdit.values["gender"] = 2
        try store.save(unrelatedEdit)
        saved.values["gender"] = 2
        XCTAssertEqual(try store.load(), saved)

        saved.interests = []
        try store.save(saved)
        XCTAssertTrue(try XCTUnwrap(store.load()).interests == nil)
        saved.interests = nil

        var refused = saved
        for (change, status) in [
            ({ $0.name = String(repeating: "n", count: 65) }, "profile.invalidName"),
            ({ $0.height = 49 }, "profile.invalidHeight"),
            ({ $0.about = String(repeating: "a", count: 501) }, "profile.invalidAbout"),
            ({ $0.seeking.ageFrom = 41 }, "profile.invalidSeeking"),
        ] as [((inout ProfileDraft) -> Void, String)] {
            refused = saved
            change(&refused)
            XCTAssertThrowsError(try store.save(refused)) {
                XCTAssertEqual(profileSaveStatus($0), status)
            }
            XCTAssertEqual(try store.load(), saved)
        }
        XCTAssertEqual(profileSaveStatus(CocoaError(.fileReadCorruptFile)), "profile.saveFailed")

        try assertClearingTypedFields(store: store, saved: saved)
    }

    private func assertClearingTypedFields(
        store: ProfileRustDraftStore, saved: ProfileDraft
    ) throws {
        // The switch clears the choices it disables, and clearing a field really clears it.
        var inputs = ProfileExtraInputs(draft: saved)
        XCTAssertEqual(inputs, ProfileExtraInputs(draft: try inputs.inserted(into: saved)))
        inputs.notLooking = true
        XCTAssertEqual(inputs.tracked.genders, [])
        inputs.name = "  "
        inputs.height = ""
        let cleared = try inputs.inserted(into: saved)
        XCTAssertEqual(cleared.name, "")
        XCTAssertNil(cleared.height)
        XCTAssertEqual(cleared.seeking, ProfileSeeking(notLooking: true))
        try store.save(cleared)
        XCTAssertEqual(try store.load(), cleared)

        inputs.notLooking = false
        inputs.height = "tall"
        XCTAssertThrowsError(try inputs.inserted(into: saved)) {
            XCTAssertEqual($0 as? ProfileInputError, .height)
        }
        inputs.height = ""
        inputs.ageTo = "old"
        XCTAssertThrowsError(try inputs.inserted(into: saved)) {
            XCTAssertEqual($0 as? ProfileInputError, .seeking)
        }
    }

    func testInterestsDelegateNormalizationAndDistinguishOmissionFromClear() throws {
        var saved = ProfileDraft()
        saved.interests = ["music"]
        var inputs = ProfileExtraInputs(draft: saved)
        XCTAssertNil(try inputs.inserted(into: ProfileDraft()).interests)

        inputs.removeInterest(at: 0)
        XCTAssertEqual(try inputs.inserted(into: ProfileDraft()).interests, [])

        XCTAssertTrue(inputs.addInterests(" Music, Art; Books \nE\u{301}COLE", pasted: true))
        let updated = try inputs.inserted(into: ProfileDraft())
        XCTAssertEqual(updated.interests, ["music, art; books", "\u{E9}cole"])
        let record = try ProfileRustDraftStore.record(from: updated)
        XCTAssertEqual(ProfileRustDraftStore.values(from: record).interests, updated.interests)

        XCTAssertFalse(inputs.addInterests("valid\nhidden\u{200B}symbol", pasted: true))
        XCTAssertEqual(try inputs.inserted(into: ProfileDraft()).interests, updated.interests)
    }

    func testHeightInputUsesCoreBoundsBeforeSaving() throws {
        let saved = ProfileDraft()
        var inputs = ProfileExtraInputs()
        for (text, expected) in [("", nil), ("50", 50), (" 272 ", 272)] as [(String, UInt32?)] {
            inputs.height = text
            XCTAssertEqual(try inputs.inserted(into: saved).height, expected)
        }
        for text in ["49", "273", "0", "-1", "1.5", "4294967296"] {
            inputs.height = text
            XCTAssertThrowsError(try inputs.inserted(into: saved)) {
                XCTAssertEqual($0 as? ProfileInputError, .height)
            }
        }
    }

    func testSeekingInputDelegatesNormalizationAndDisabledFieldsToCore() throws {
        let saved = ProfileDraft()
        var inputs = ProfileExtraInputs()
        inputs.genders = [2, 1]
        inputs.ageFrom = " 018 "
        inputs.ageTo = "120"
        XCTAssertEqual(
            try inputs.inserted(into: saved).seeking,
            ProfileSeeking(genders: [1, 2], ageFrom: 18, ageTo: 120))
        for text in ["17", "121", "4294967296", "wrong"] {
            inputs.ageFrom = text
            XCTAssertThrowsError(try inputs.inserted(into: saved)) {
                XCTAssertEqual($0 as? ProfileInputError, .seeking)
            }
        }
        inputs.genders = [999]
        inputs.notLooking = true
        XCTAssertEqual(try inputs.inserted(into: saved).seeking, ProfileSeeking(notLooking: true))
        inputs.notLooking = false
        inputs.ageFrom = ""
        inputs.ageTo = ""
        XCTAssertThrowsError(try inputs.inserted(into: saved)) {
            XCTAssertEqual($0 as? ProfileInputError, .seeking)
        }
    }

    func testFailedRustImportLeavesJSONAvailableForRetry() throws {
        let root = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        try FileManager.default.createDirectory(at: root, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: root) }
        let slots = IdentitySlotStore(root: root, legacyStore: .forSlot(UUID()))
        let slot = try slots.create()
        let candidate = IdentityCandidate(location: .slot(slot.slot.id), state: .ready)
        let json = ProfileDraftStore(root: root, candidate: candidate, peerId: slot.peerId)
        try json.writeLegacyFixture(["birthYear": 1_900, "birthMonth": 2, "birthDay": 29])
        let saved = try Data(contentsOf: json.file)
        let rust = ProfileRustDraftStore(
            root: root, candidate: candidate, peerId: slot.peerId,
            key: try slots.open(candidate.location))
        XCTAssertThrowsError(try rust.load())
        XCTAssertEqual(try Data(contentsOf: json.file), saved)
    }

    func testPreviewUsesSavedDraftInsteadOfUnsavedEditorValues() throws {
        let root = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        try FileManager.default.createDirectory(at: root, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: root) }
        let slots = IdentitySlotStore(root: root)
        let slot = try slots.create()
        let candidate = IdentityCandidate(location: .slot(slot.slot.id), state: .ready)
        let draft = ProfileDraftStore(root: root, candidate: candidate, peerId: slot.peerId)
        try draft.writeLegacyFixture(["gender": 1])
        let unsavedEditorValues: [String: UInt32] = ["gender": 2]
        let savedPreview = try ProfilePublicPreview(draft: XCTUnwrap(draft.load()))
        let unsavedPreview = try ProfilePublicPreview(draft: unsavedEditorValues)
        XCTAssertNotEqual(savedPreview.fields, unsavedPreview.fields)
        XCTAssertEqual(savedPreview.fields.first?.scaleKey, "gender")
        XCTAssertEqual(try draft.load(), ["gender": 1])
    }

    func testPublicPreviewOmitsEveryUnpublishedScaleAndKeepsExactBirthParts() throws {
        let empty = try ProfilePublicPreview(draft: [:])
        XCTAssertTrue(empty.fields.isEmpty)
        XCTAssertEqual(empty.birth, ProfileBirthParts(year: nil, month: nil, day: nil))
        XCTAssertNil(empty.youngest)
        XCTAssertNil(empty.oldest)

        let scale = try XCTUnwrap(profileScales().first { $0.key != "gender" })
        let choice = try XCTUnwrap(scale.choices.first)
        let preview = try ProfilePublicPreview(draft: [
            scale.key: choice.code,
            "gender": 0,
            "birthMonth": 2,
            "birthDay": 29,
        ])
        XCTAssertEqual(
            preview.fields, [ProfilePublicField(scaleKey: scale.key, choiceKey: choice.key)])
        XCTAssertEqual(preview.birth, ProfileBirthParts(year: nil, month: 2, day: 29))
        XCTAssertNil(preview.youngest)
        XCTAssertNil(preview.oldest)

        let aged = try ProfilePublicPreview(draft: ["birthYear": 1_950])
        XCTAssertNotNil(aged.youngest)
        XCTAssertNotNil(aged.oldest)
        XCTAssertLessThanOrEqual(try XCTUnwrap(aged.youngest), try XCTUnwrap(aged.oldest))
        XCTAssertThrowsError(try ProfilePublicPreview(draft: [scale.key: UInt32.max]))
        XCTAssertThrowsError(try ProfilePublicPreview(draft: ["unknown": 1]))
    }

    func testBirthPartsStayOptionalAndUseSharedCoreValidation() throws {
        let empty = try ProfileBirthParts(yearText: "", monthText: "", dayText: "")
        XCTAssertEqual(empty, ProfileBirthParts(year: nil, month: nil, day: nil))
        try empty.validate()
        XCTAssertEqual(empty.inserted(into: ["gender": 0]), ["gender": 0])

        let yearless = try ProfileBirthParts(yearText: "", monthText: "2", dayText: "29")
        try yearless.validate()
        XCTAssertEqual(yearless.inserted(into: [:]), ["birthMonth": 2, "birthDay": 29])
        XCTAssertThrowsError(try ProfileBirthParts(yearText: "no", monthText: "", dayText: ""))
        XCTAssertThrowsError(
            try ProfileBirthParts(yearText: "1900", monthText: "2", dayText: "29"))
        for year in ["0", "-1", "2147483648", "10000"] {
            XCTAssertThrowsError(try ProfileBirthParts(yearText: year, monthText: "", dayText: ""))
        }
        let spaced = try ProfileBirthParts(
            yearText: " 2000 ", monthText: "\u{00A0}2", dayText: "29 ")
        XCTAssertEqual(spaced, ProfileBirthParts(year: 2_000, month: 2, day: 29))
    }

    func testPeerNamedDraftCopiesIntoSlotWithoutChangingSource() throws {
        let root = FileManager.default.temporaryDirectory
            .appendingPathComponent("dyapp-profile-test-\(UUID().uuidString)", isDirectory: true)
        let slots = IdentitySlotStore(root: root, legacyStore: PlatformKeyStore.forSlot(UUID()))
        let slot = try slots.create()
        let old = root.appendingPathComponent("profile-draft-\(slot.peerId).json")
        try JSONEncoder().encode(["zodiac": UInt32(3)]).write(to: old)
        let candidate = IdentityCandidate(location: .slot(slot.slot.id), state: .ready)
        let draft = ProfileDraftStore(root: root, candidate: candidate, peerId: slot.peerId)

        XCTAssertEqual(try draft.load(), ["zodiac": 3])
        XCTAssertTrue(FileManager.default.fileExists(atPath: draft.file.path))
        try draft.writeLegacyFixture(["zodiac": 4])
        XCTAssertEqual(try draft.load(), ["zodiac": 4])
        XCTAssertEqual(
            try JSONDecoder().decode([String: UInt32].self, from: Data(contentsOf: old)),
            ["zodiac": 3])
        try slots.remove(slot.slot.id, confirming: slot.peerId)
        XCTAssertFalse(FileManager.default.fileExists(atPath: draft.file.path))
        XCTAssertTrue(FileManager.default.fileExists(atPath: old.path))
    }

    func testInvalidBirthCannotReplaceSavedDraft() throws {
        let root = FileManager.default.temporaryDirectory
            .appendingPathComponent("dyapp-profile-test-\(UUID().uuidString)", isDirectory: true)
        let slots = IdentitySlotStore(root: root, legacyStore: PlatformKeyStore.forSlot(UUID()))
        let slot = try slots.create()
        let candidate = IdentityCandidate(location: .slot(slot.slot.id), state: .ready)
        let store = ProfileRustDraftStore(
            root: root, candidate: candidate, peerId: slot.peerId,
            key: try slots.open(candidate.location))
        let saved = ProfileDraft()
        try store.save(saved)
        XCTAssertEqual(try store.load(), saved)
        let impossible = ProfileBirthParts(year: 1_900, month: 2, day: 29)
        let refused = ProfileDraft(values: impossible.inserted(into: ["gender": 1]))
        XCTAssertThrowsError(try store.save(refused)) { error in
            XCTAssertEqual(error as? ProfileBirthError, .invalid)
        }
        XCTAssertEqual(try store.load(), saved)
    }
}
