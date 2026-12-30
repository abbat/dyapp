import Foundation

#if DEBUG && IOS_UI_FIXTURES
    private let chatDeliveryEvidenceTimestamp: UInt64 = 1_767_278_400_000

    func chatDeliveryEvidence(_ loaded: ChatThread, me: String) -> ChatThread {
        var shown = loaded
        guard let first = loaded.items.first, case .text(let sample) = first else { return shown }
        let states: [(delivery: ChatDelivery, read: Bool)] = [
            (.pending, false), (.nodeAccepted, false), (.deviceReceived, false),
            (.deviceReceived, true),
        ]
        shown.state = .open
        shown.items = states.enumerated().map { index, state in
            var message = sample
            message.author = me
            message.id = Data([UInt8(index + 1)])
            message.text = "Delivery \(index + 1)"
            message.sentAtMs = chatDeliveryEvidenceTimestamp
            message.delivery = state.delivery
            message.read = state.read
            message.edited = false
            message.deleted = false
            return .text(message: message)
        }
        for deleted in [false, true] {
            var message = sample
            message.author = me
            message.id = Data([deleted ? 6 : 5])
            message.text = deleted ? nil : "Edited delivery"
            message.sentAtMs = chatDeliveryEvidenceTimestamp
            message.delivery = .deviceReceived
            message.read = true
            message.edited = !deleted
            message.deleted = deleted
            shown.items.append(.text(message: message))
        }
        return shown
    }
#endif
