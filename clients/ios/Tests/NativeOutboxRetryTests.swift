#if DEBUG && IOS_UI_FIXTURES
    @testable import DYApp
    import Foundation
    import XCTest

    private final class OutboxStageReceipt: MobileMailDiagnostics, @unchecked Sendable {
        static let shared = OutboxStageReceipt()
        private let lock = NSLock()
        private var events: [String] = []

        func record(line: String) {
            NSLog("DYAPP_MAIL_STAGE %@", line)
            lock.withLock {
                if line.hasPrefix("stage=node_acceptance ") || line.hasPrefix("stage=outbox_retry ")
                {
                    events.append(line)
                }
            }
        }

        func clear() {
            lock.withLock { events.removeAll() }
        }

        func contains(stage: String, result: String) -> Bool {
            lock.withLock {
                events.contains {
                    $0.hasPrefix("stage=\(stage) ") && $0.hasSuffix(" result=\(result)")
                }
            }
        }
    }

    @MainActor
    final class NativeOutboxRetryTests: XCTestCase {
        private let payload = "Native outbox retry receipt"

        func testRefusedWriteRetriesAndReachesTheRecipientWithTheCommittedID() async throws {
            setTestNodeIdPowBits(bits: 8)
            setTestProfilePowBits(bits: 4)
            defer {
                setTestNodeIdPowBits(bits: 22)
                setTestProfilePowBits(bits: 11)
            }
            let sender = try ChatTestPeer.published()
            let recipient = try ChatTestPeer.published()
            try establish(sender, recipient)
            let id = try await retryWhileRefused(sender, recipient)
            try verifyDelivered(sender, recipient, id: id)
        }

        private func establish(
            _ sender: ChatTestPeer.Published, _ recipient: ChatTestPeer.Published
        ) throws {
            _ = try sender.session.sendText(peerId: recipient.peer, text: "Outbox invitation")
            try ChatTestPeer.retrying("outbox invitation") {
                _ = try recipient.session.receive()
                try require(
                    recipient.session.chatHistory(peerId: sender.peer).messages.contains {
                        $0.author == sender.peer && $0.text == "Outbox invitation"
                    })
            }
            _ = try recipient.session.sendText(peerId: sender.peer, text: "Outbox reply")
            try ChatTestPeer.retrying("outbox reply") {
                _ = try sender.session.receive()
                try require(
                    sender.session.chatHistory(peerId: recipient.peer).messages.contains {
                        $0.author == recipient.peer && $0.text == "Outbox reply"
                    })
            }
            XCTAssertEqual(try sender.session.state(peerId: recipient.peer), .open)
            XCTAssertEqual(try recipient.session.state(peerId: sender.peer), .open)
        }

        private func retryWhileRefused(
            _ sender: ChatTestPeer.Published, _ recipient: ChatTestPeer.Published
        ) async throws -> Data {
            let receipt = OutboxStageReceipt.shared
            enableMailDiagnostics(sink: receipt)
            try await changeDenyList("hold", mailbox: recipient.mailbox)
            let id: Data
            do {
                receipt.clear()
                id = try requireQueued(sender, recipient)
                XCTAssertTrue(receipt.contains(stage: "node_acceptance", result: "refused"))
                receipt.clear()
                try ChatTestPeer.retrying("the sender to reschedule its refused write") {
                    try advanceSender(sender)
                    try require(receipt.contains(stage: "outbox_retry", result: "completed"))
                }
                let messages = try recipient.session.chatHistory(peerId: sender.peer).messages
                XCTAssertFalse(messages.contains { $0.text == payload })
            } catch {
                try? await changeDenyList("release", mailbox: recipient.mailbox)
                throw error
            }
            try await changeDenyList("release", mailbox: recipient.mailbox)
            return id
        }

        private func requireQueued(
            _ sender: ChatTestPeer.Published, _ recipient: ChatTestPeer.Published
        ) throws -> Data {
            let write = try sender.session.submitText(peerId: recipient.peer, text: payload)
            guard case let .queued(id, _) = write else {
                throw CocoaError(.fileWriteUnknown)
            }
            return id
        }

        private func advanceSender(_ sender: ChatTestPeer.Published) throws {
            do {
                _ = try sender.session.receive()
            } catch CoreError.Failed(let detail) where detail == "node replied NotFound" {
                // Retry runs before mailbox receive. Two refusals can open the only node's circuit.
                return
            }
        }

        private func verifyDelivered(
            _ sender: ChatTestPeer.Published, _ recipient: ChatTestPeer.Published, id: Data
        ) throws {
            try ChatTestPeer.retrying("the original outbox ID") {
                try advanceSender(sender)
                _ = try recipient.session.receive()
                try require(
                    recipient.session.chatHistory(peerId: sender.peer).messages.contains {
                        $0.author == sender.peer && $0.id == id && $0.text == payload
                    })
            }
            _ = try recipient.session.receive()
            let copies = try recipient.session.chatHistory(peerId: sender.peer).messages.filter {
                $0.text == payload
            }
            XCTAssertEqual(copies.map(\.id), [id])
        }

        private func require(_ ready: Bool) throws {
            guard ready else { throw CocoaError(.fileReadNoSuchFile) }
        }

        private func changeDenyList(_ action: String, mailbox: String) async throws {
            let endpoint = try XCTUnwrap(URL(string: "http://127.0.0.1:33450/\(action)/\(mailbox)"))
            var request = URLRequest(url: endpoint, timeoutInterval: 65)
            request.httpMethod = "POST"
            let (_, response) = try await URLSession.shared.data(for: request)
            guard (response as? HTTPURLResponse)?.statusCode == 204 else {
                throw CocoaError(.fileWriteUnknown)
            }
        }
    }
#endif
