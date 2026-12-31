@testable import DYApp
import SwiftUI
import XCTest

final class ChatListPreviewTests: XCTestCase {
    func testTypedMediaDoesNotFallBackToNoMessages() {
        let photo = ChatListPreview(body: .photo, forwarded: true, sentAtMs: 42)
        let photoLabel = NSLocalizedString("chat.photo", comment: "")
        XCTAssertEqual(
            chatListPreview(photo),
            String(format: NSLocalizedString("chats.forwarded", comment: ""), photoLabel))
        let sticker = ChatListPreview(
            body: .sticker(emoji: "\u{1f63a}", packName: "Cats"), forwarded: false, sentAtMs: nil)
        XCTAssertEqual(chatListPreview(sticker), "\u{1f63a} Cats")
    }

    func testReactionPreviewUsesEmojiAndLabel() {
        let preview = ChatListPreview(
            body: .reaction(emoji: "\u{1F44D}"), forwarded: false, sentAtMs: 42)
        let expected = "\u{1F44D} \(NSLocalizedString("reaction.picker", comment: ""))"
        XCTAssertEqual(chatListPreview(preview), expected)
    }

    func testEmptyAndDeletedPreviewsHaveDistinctLabels() {
        let empty = ChatListPreview(body: .empty, forwarded: false, sentAtMs: nil)
        let deleted = ChatListPreview(body: .deleted, forwarded: false, sentAtMs: 42)
        XCTAssertEqual(chatListPreview(empty), NSLocalizedString("chats.noMessages", comment: ""))
        XCTAssertEqual(chatListPreview(deleted), NSLocalizedString("chats.deleted", comment: ""))
    }

    func testProfilePreviewShowsOnlyTheShortPeerID() {
        let peer = String(repeating: "a", count: 58) + "123456"
        let preview = ChatListPreview(body: .profile(peerId: peer), forwarded: false, sentAtMs: nil)
        let expected = String(
            format: NSLocalizedString("chats.profileLink", comment: ""), "@123456")
        XCTAssertEqual(chatListPreview(preview), expected)
    }

    @MainActor
    func testNarrowChatRowGrowsForTheFullPreviewAtAccessibilitySizes() {
        let longText = "One two three four five six seven eight nine ten eleven twelve thirteen."
        for size in [DynamicTypeSize.large, .accessibility3] {
            let short = rowHeight("One", size: size, width: 240)
            let narrow = rowHeight(longText, size: size, width: 240)
            let wide = rowHeight(longText, size: size, width: 390)
            XCTAssertGreaterThan(narrow, short)
            if size.isAccessibilitySize {
                XCTAssertGreaterThan(narrow, wide)
            }
        }
    }

    @MainActor
    private func rowHeight(_ text: String, size: DynamicTypeSize, width: CGFloat) -> CGFloat {
        let row = ChatRow(
            peerId: "peer", state: .open, lastMessage: nil,
            preview: ChatListPreview(body: .text(text: text), forwarded: false, sentAtMs: 42),
            unreadCount: 2, muted: true)
        let host = UIHostingController(
            rootView: ChatListRow(row: row, contact: nil, photos: PeerPhotos(), photo: nil)
                .dynamicTypeSize(size)
                .frame(width: width))
        return host.sizeThatFits(in: CGSize(width: width, height: .greatestFiniteMagnitude)).height
    }

    func testUnavailableStickerUsesDifferentCopyFromManualLoadFailure() {
        let missing: Result<ChatStickerImage, Error> = .success(.unavailable)
        let failure: Result<ChatStickerImage, Error> = .failure(URLError(.notConnectedToInternet))
        XCTAssertEqual(
            ChatStickerRow.loadFailureNotice(missing, manually: false), "stickerImage.unavailable")
        XCTAssertEqual(
            ChatStickerRow.loadFailureNotice(missing, manually: true), "stickerImage.unavailable")
        XCTAssertEqual(
            ChatStickerRow.loadFailureNotice(failure, manually: true), "stickerImage.failed")
        XCTAssertNil(ChatStickerRow.loadFailureNotice(failure, manually: false))
        XCTAssertNil(ChatStickerRow.loadFailureNotice(.success(.onTap), manually: false))
    }

    func testReceivedStickerPackUsesTheTypedFailureNotice() {
        let cases: [(StickerPackSaveFailure?, LocalizedStringKey)] = [
            (.fetch, "sticker.pack.fetch"),
            (.invalid, "sticker.pack.invalid"),
            (.quota, "sticker.pack.quota"),
            (.storage, "sticker.pack.storage"),
            (.stickerMissing, "sticker.pack.missing"),
            (nil, "sticker.pack.unknown"),
        ]
        for (failure, expected) in cases {
            XCTAssertEqual(receivedStickerPackFailureNotice(failure), expected)
        }
    }

    func testCoreBoundedTextIsRenderedVerbatim() {
        let text = "First line\nSecond line\u{2026}"
        let preview = ChatListPreview(body: .text(text: text), forwarded: false, sentAtMs: nil)
        XCTAssertEqual(chatListPreview(preview), text)
    }
}
