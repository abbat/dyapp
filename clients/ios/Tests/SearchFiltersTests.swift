@testable import DYApp
import XCTest

final class SearchFiltersTests: XCTestCase {
    private func failure(_ inputs: SearchFilterInputs) -> String {
        do {
            _ = try inputs.conditions()
            return ""
        } catch {
            return searchErrorKey(error)
        }
    }

    func testOnlyOfferedFiltersBecomeConditions() throws {
        var inputs = SearchFilterInputs()
        inputs.ageMin = "30"
        inputs.heightMin = "170"
        inputs.country = "DE"
        inputs.place = 7
        XCTAssertTrue(try inputs.conditions().isEmpty)
        inputs.offered = [4, 20]
        XCTAssertEqual(try inputs.conditions().map(\.field), [4, 20])
        XCTAssertEqual(try inputs.conditions().map(\.strings), [["DE"], ["7"]])
    }

    func testInterestUsesCoreNormalizationOnlyWhenOffered() throws {
        var inputs = SearchFilterInputs()
        inputs.interest = " E\u{301}COLE "
        XCTAssertFalse(inputs.interestOffered)
        XCTAssertTrue(try inputs.conditions().isEmpty)
        inputs.offered = [19]
        XCTAssertTrue(inputs.interestOffered)
        XCTAssertEqual(try inputs.conditions().map(\.strings), [["\u{E9}cole"]])

        inputs.interest = "music\nother"
        XCTAssertEqual(failure(inputs), "search.interestInvalid")
        inputs.offered = []
        XCTAssertTrue(try inputs.conditions().isEmpty)
    }

    func testSelectedPlaceSurvivesHiddenCountryWithoutUsingTypedPlaceText() throws {
        var inputs = SearchFilterInputs()
        inputs.offered = [20]
        inputs.country = "DE"
        inputs.place = UInt32.max
        XCTAssertEqual(try inputs.conditions().map(\.field), [20])
        XCTAssertEqual(try inputs.conditions().map(\.strings), [["4294967295"]])
        inputs.place = nil
        inputs.placeText = "arbitrary city text"
        XCTAssertTrue(try inputs.conditions().isEmpty)
    }

    func testBadOrReversedRangesNameTheirField() throws {
        var inputs = SearchFilterInputs()
        inputs.offered = [1_001, 46]
        XCTAssertEqual(try inputs.conditions().count, 0)
        inputs.ageMin = "old"
        XCTAssertEqual(failure(inputs), "search.ageInvalid")
        inputs.ageMin = "30"
        inputs.ageMax = "20"
        XCTAssertEqual(failure(inputs), "search.ageInvalid")
        inputs.ageMax = ""
        XCTAssertEqual(try inputs.conditions().count, 1)
        inputs.heightMin = "tall"
        XCTAssertEqual(failure(inputs), "search.heightInvalid")
        inputs.heightMin = "190"
        inputs.heightMax = "170"
        XCTAssertEqual(failure(inputs), "search.heightInvalid")
    }

    func testRawRangeWhitespaceAndHiddenInvalidInputUseCoreRules() throws {
        var inputs = SearchFilterInputs()
        inputs.offered = [1_001, 46]
        for value in ["\u{feff}", "\u{a0}", " \t\n"] {
            inputs.ageMin = value
            inputs.heightMax = value
            XCTAssertTrue(try inputs.conditions().isEmpty)
        }
        for value in ["\u{85}", "\u{1c}", "4294967296", "invalid"] {
            inputs.ageMin = value
            inputs.heightMax = value
            inputs.offered = []
            XCTAssertTrue(try inputs.conditions().isEmpty)
            inputs.offered = [1_001]
            XCTAssertEqual(failure(inputs), "search.ageInvalid")
            inputs.offered = [46]
            XCTAssertEqual(failure(inputs), "search.heightInvalid")
        }
    }

    func testRawHeightBoundsAreNotParsedByTheSwiftAdapter() throws {
        var inputs = SearchFilterInputs()
        inputs.offered = [46]
        inputs.ageMin = "hidden invalid age"
        inputs.heightMin = "\u{feff}170\u{a0}"
        inputs.heightMax = " 180 "
        let conditions = try inputs.conditions()
        XCTAssertEqual(conditions.map(\.field), [46])
        XCTAssertEqual(conditions.map(\.ints), [[170, 180]])
    }

    func testPickedScaleAppliesOnlyWhenOffered() throws {
        let scale = try XCTUnwrap(profileScales().first)
        let code = try XCTUnwrap(scale.choices.first?.code)
        var inputs = SearchFilterInputs()
        inputs.picked = [scale.key: code]
        XCTAssertTrue(try inputs.conditions().isEmpty)
        inputs.offered = [scale.field]
        XCTAssertEqual(try inputs.conditions().map(\.ints), [[Int64(code)]])
        inputs.picked = [scale.key: 0]
        XCTAssertTrue(try inputs.conditions().isEmpty)
    }

    func testMutualNeedsBothSeekingFieldsOffered() {
        var inputs = SearchFilterInputs()
        inputs.mutual = true
        inputs.offered = [53]
        XCTAssertFalse(inputs.mutualWanted)
        inputs.offered = [53, 54]
        XCTAssertTrue(inputs.mutualWanted)
    }

    func testEmployerUsesIndividualExcludedCompaniesAndIgnoresBlankRows() {
        var inputs = SearchFilterInputs()
        inputs.company = " Acme ; ;Globex"
        XCTAssertEqual(
            String(describing: inputs.employer()), String(describing: SearchEmployer.any))
        inputs.employerKind = .same
        XCTAssertEqual(
            String(describing: inputs.employer()),
            String(describing: SearchEmployer.same(company: "Acme ; ;Globex")))
        inputs.employerKind = .exclude
        inputs.excludedCompanies = [" Acme; Inc ", " ", "Globex"]
        XCTAssertEqual(
            String(describing: inputs.employer()),
            String(describing: SearchEmployer.exclude(companies: ["Acme; Inc", "Globex"])))
        inputs.excludedCompanies = ["  "]
        XCTAssertEqual(
            String(describing: inputs.employer()), String(describing: SearchEmployer.any))
    }

    func testEmployerWhitespaceUsesTheLinuxCoreContract() {
        var inputs = SearchFilterInputs()
        inputs.employerKind = .same
        inputs.company = "\u{feff}\u{a0}"
        XCTAssertEqual(
            String(describing: inputs.employer()), String(describing: SearchEmployer.any))
        inputs.company = "\u{85}"
        XCTAssertEqual(
            String(describing: inputs.employer()),
            String(describing: SearchEmployer.same(company: "\u{85}")))
        inputs.employerKind = .exclude
        inputs.excludedCompanies = ["\u{feff}\u{a0}", "\u{85}"]
        XCTAssertEqual(
            String(describing: inputs.employer()),
            String(describing: SearchEmployer.exclude(companies: ["\u{85}"])))
    }

    func testCoreErrorsMapToStatusTexts() {
        XCTAssertEqual(
            searchErrorKey(CoreError.Failed(message: "notConnected")), "search.notConnected")
        XCTAssertEqual(
            searchErrorKey(CoreError.Failed(message: "mutual unavailable")),
            "search.mutualUnavailable")
        XCTAssertEqual(searchErrorKey(CoreError.Failed(message: "other")), "search.failed")
    }

    func testFailedSamplesWithNoVerifiedProfilesReportAnIncompleteSample() {
        let empty = ProfileSearchResult(offered: [], profiles: [], partial: false, failures: [])
        let timeout = ProfileSearchResult(
            offered: [], profiles: [], partial: true, failures: [.timeout])
        let invalid = ProfileSearchResult(
            offered: [], profiles: [], partial: false, failures: [.invalid])
        let incomplete = String(
            format: NSLocalizedString("search.partial", comment: ""), 0)
        XCTAssertEqual(searchCountText(empty), NSLocalizedString("search.empty", comment: ""))
        XCTAssertEqual(searchCountText(timeout), incomplete)
        XCTAssertEqual(searchCountText(invalid), incomplete)
    }

    func testRateLimitRoundsUpToWholeSeconds() {
        XCTAssertTrue(searchFailureText(.rateLimited(retryAfterMs: 1_001)).contains("2"))
    }
}
