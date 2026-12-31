@testable import DYApp
import XCTest

final class ChatPresentationTests: XCTestCase {
    private var utc: Calendar {
        var calendar = Calendar(identifier: .gregorian)
        calendar.timeZone = TimeZone(secondsFromGMT: 0) ?? .current
        return calendar
    }

    private func at(_ seconds: UInt64) -> UInt64 { seconds * 1_000 }

    private func text(_ author: String, id: UInt8, sentAtMs: UInt64?) -> ChatItem {
        .text(
            message: ChatMessage(
                groupId: Data([9]), author: author, id: Data([id]), text: "message-\(id)",
                edited: false, deleted: false, unread: false, forwarded: false, delivery: nil,
                read: false, sentAtMs: sentAtMs, reactions: []))
    }

    private func photo(id: UInt8, sentAtMs: UInt64) -> ChatItem {
        .photo(
            photo: ChatPhoto(
                groupId: Data([9]), author: "me", id: Data([id]), hlc: 1, sentAtMs: sentAtMs,
                size: 0, mime: "image/jpeg", preview: Data(), width: 1, height: 1,
                unread: false, forwarded: false, delivery: nil, reactions: []))
    }

    private func sticker(id: UInt8, sentAtMs: UInt64) -> ChatItem {
        .sticker(
            sticker: ChatSticker(
                groupId: Data([9]), author: "me", id: Data([id]), hlc: 1, sentAtMs: sentAtMs,
                packId: Data(repeating: 0, count: 32), sha256: Data(repeating: 0, count: 32),
                emoji: "x", packName: "pack", unread: false, delivery: nil, reactions: []))
    }

    private func messages(_ rows: [ChatPresentationRow]) -> [ChatMessagePresentation] {
        rows.compactMap {
            guard case .message(let message) = $0 else { return nil }
            return message
        }
    }

    func testAuthorWindowAndOrderingBoundaries() {
        let start = at(1_767_276_000)
        let rows = chatPresentationRows(
            [
                text("me", id: 1, sentAtMs: start),
                text("me", id: 2, sentAtMs: start + 900_000),
                text("me", id: 3, sentAtMs: start + 1_801_000),
                text("peer", id: 4, sentAtMs: start + 1_801_001),
                text("me", id: 5, sentAtMs: start + 900_001),
            ], calendar: utc)
        let presented = messages(rows)
        XCTAssertEqual(
            Array(Dictionary(grouping: presented, by: \.groupKey).values).map(\.count).sorted(),
            [1, 1, 1, 2])
        XCTAssertEqual(presented.map(\.startsGroup), [true, false, true, true, true])
        XCTAssertEqual(presented.map(\.endsGroup), [false, true, true, true, true])
    }

    func testLocalDayAndNullTimeBoundaries() {
        let beforeMidnight = at(1_767_311_940)
        let rows = chatPresentationRows(
            [
                text("me", id: 1, sentAtMs: beforeMidnight),
                text("me", id: 2, sentAtMs: beforeMidnight + 60_000),
                text("peer", id: 3, sentAtMs: beforeMidnight + 90_000),
                text("peer", id: 4, sentAtMs: nil), text("peer", id: 5, sentAtMs: nil),
            ], calendar: utc)
        XCTAssertEqual(rows.filter { if case .day = $0 { true } else { false } }.count, 2)
        XCTAssertEqual(Set(messages(rows).map(\.groupKey)).count, 5)
        let legacy = chatPresentationRows([text("me", id: 6, sentAtMs: nil)], calendar: utc)
        XCTAssertEqual(legacy.count, 1)
        XCTAssertNil(chatClock(nil))
    }

    func testMixedMediaIDsAndCompactLabels() throws {
        let timestamp = at(1_767_278_400)
        let items = [
            text("me", id: 1, sentAtMs: timestamp), photo(id: 2, sentAtMs: timestamp),
            sticker(id: 3, sentAtMs: timestamp),
        ]
        let rows = chatPresentationRows(items, calendar: utc)
        let presented = messages(rows)
        XCTAssertEqual(Set(presented.map(\.groupKey)).count, 1)
        XCTAssertEqual(Set(presented.map(\.rowID)).count, items.count)
        XCTAssertEqual(rows.map(\.id), chatPresentationRows(items, calendar: utc).map(\.id))
        XCTAssertEqual(rows.last?.id, .message(try XCTUnwrap(items.last).rowID))
        let date = Date(timeIntervalSince1970: Double(timestamp) / 1_000)
        XCTAssertEqual(chatClock(timestamp), date.formatted(date: .omitted, time: .shortened))
        XCTAssertNotEqual(chatClock(timestamp), date.formatted(date: .numeric, time: .shortened))
        XCTAssertFalse(chatDayLabel(timestamp).isEmpty)
    }

    func testLongGroupScrollTargetIsActualLatestMessage() throws {
        let timestamp = at(1_767_278_400)
        let items = (0..<60).map { text("me", id: UInt8($0), sentAtMs: timestamp) }
        let rows = chatPresentationRows(items, calendar: utc)
        XCTAssertEqual(Set(messages(rows).map(\.groupKey)).count, 1)
        XCTAssertEqual(rows.last?.id, .message(try XCTUnwrap(items.last).rowID))
    }
}
