import Foundation

struct ChatRowID: Hashable {
    let kind: String
    let group: Data
    let author: String
    let id: Data
}

struct ChatDayID: Hashable {
    let year: Int
    let month: Int
    let day: Int
}

enum ChatPresentationID: Hashable {
    case day(ChatDayID)
    case message(ChatRowID)
}

struct ChatMessagePresentation {
    let rowID: ChatRowID
    let groupKey: ChatRowID
    let item: ChatItem
    let startsGroup: Bool
    var endsGroup = false
}

enum ChatPresentationRow: Identifiable {
    case day(ChatDayID, sentAtMs: UInt64)
    case message(ChatMessagePresentation)

    var id: ChatPresentationID {
        switch self {
        case .day(let day, _):
            .day(day)

        case .message(let message):
            .message(message.rowID)
        }
    }
}

extension ChatItem {
    var rowID: ChatRowID {
        switch self {
        case .text(let message):
            ChatRowID(kind: "text", group: message.groupId, author: message.author, id: message.id)

        case .photo(let photo):
            ChatRowID(kind: "photo", group: photo.groupId, author: photo.author, id: photo.id)

        case .sticker(let sticker):
            ChatRowID(
                kind: "sticker", group: sticker.groupId, author: sticker.author, id: sticker.id)
        }
    }

    var author: String {
        switch self {
        case .text(let message):
            message.author

        case .photo(let photo):
            photo.author

        case .sticker(let sticker):
            sticker.author
        }
    }

    var sentAtMs: UInt64? {
        switch self {
        case .text(let message):
            message.sentAtMs

        case .photo(let photo):
            photo.sentAtMs

        case .sticker(let sticker):
            sticker.sentAtMs
        }
    }
}

private func chatDate(_ milliseconds: UInt64) -> Date {
    Date(timeIntervalSince1970: Double(milliseconds) / 1_000)
}

private func chatDayID(_ milliseconds: UInt64, calendar: Calendar) -> ChatDayID {
    let parts = calendar.dateComponents([.year, .month, .day], from: chatDate(milliseconds))
    return ChatDayID(year: parts.year ?? 0, month: parts.month ?? 0, day: parts.day ?? 0)
}

private func sameChatGroup(_ previous: ChatItem?, _ current: ChatItem, calendar: Calendar) -> Bool {
    guard let previous, previous.author == current.author,
        let before = previous.sentAtMs, let after = current.sentAtMs
    else { return false }
    let elapsed = chatDate(after).timeIntervalSince(chatDate(before))
    return elapsed >= 0 && elapsed <= 15 * 60
        && calendar.isDate(chatDate(before), inSameDayAs: chatDate(after))
}

func chatPresentationRows(_ items: [ChatItem], calendar: Calendar = .current)
    -> [ChatPresentationRow]
{
    var rows: [ChatPresentationRow] = []
    var currentGroup: ChatRowID?
    var currentDay: ChatDayID?
    var previous: ChatItem?
    for item in items {
        let itemDay = item.sentAtMs.map { chatDayID($0, calendar: calendar) }
        if let itemDay, let sentAtMs = item.sentAtMs, itemDay != currentDay {
            rows.append(.day(itemDay, sentAtMs: sentAtMs))
            currentDay = itemDay
            currentGroup = nil
            previous = nil
        }
        let startsGroup = !sameChatGroup(previous, item, calendar: calendar)
        if startsGroup || currentGroup == nil { currentGroup = item.rowID }
        let presentation = ChatMessagePresentation(
            rowID: item.rowID, groupKey: currentGroup ?? item.rowID, item: item,
            startsGroup: startsGroup)
        rows.append(.message(presentation))
        previous = item
    }
    for index in rows.indices {
        guard case .message(var current) = rows[index] else { continue }
        if index + 1 < rows.count, case .message(let next) = rows[index + 1] {
            current.endsGroup = next.groupKey != current.groupKey
        } else {
            current.endsGroup = true
        }
        rows[index] = .message(current)
    }
    return rows
}

func chatDayLabel(_ milliseconds: UInt64) -> String {
    chatDate(milliseconds).formatted(date: .abbreviated, time: .omitted)
}

func chatClock(_ milliseconds: UInt64?) -> String? {
    guard let milliseconds else { return nil }
    return chatDate(milliseconds).formatted(date: .omitted, time: .shortened)
}
