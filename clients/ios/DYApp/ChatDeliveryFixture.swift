import Foundation

#if DEBUG && IOS_UI_FIXTURES
    func chatDeliveryEvidence(_ loaded: ChatHistory, me: String) -> ChatHistory {
        var shown = loaded
        guard let sample = loaded.messages.first else { return shown }
        let states: [(delivery: ChatDelivery, read: Bool)] = [
            (.pending, false), (.nodeAccepted, false), (.deviceReceived, false),
            (.deviceReceived, true),
        ]
        shown.state = .open
        shown.messages = states.enumerated().map { index, state in
            var message = sample
            message.author = me
            message.id = Data([UInt8(index + 1)])
            message.text = "Delivery \(index + 1)"
            message.delivery = state.delivery
            message.read = state.read
            message.edited = false
            message.deleted = false
            return message
        }
        for deleted in [false, true] {
            var message = sample
            message.author = me
            message.id = Data([deleted ? 6 : 5])
            message.text = deleted ? nil : "Edited delivery"
            message.delivery = .deviceReceived
            message.read = true
            message.edited = !deleted
            message.deleted = deleted
            shown.messages.append(message)
        }
        return shown
    }
#endif
