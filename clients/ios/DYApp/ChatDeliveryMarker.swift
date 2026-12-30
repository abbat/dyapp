import SwiftUI

enum ChatDeliveryMarkerState: String {
    case pending
    case nodeAccepted
    case deviceReceived
    case read

    var labelKey: String {
        switch self {
        case .pending:
            "chat.pending"

        case .nodeAccepted:
            "chat.sent"

        case .deviceReceived:
            "chat.delivered"

        case .read:
            "chat.read"
        }
    }
}

func chatDeliveryMarkerState(_ message: ChatMessage) -> ChatDeliveryMarkerState? {
    guard !message.deleted, let delivery = message.delivery else { return nil }
    if message.read, !message.edited { return .read }
    return switch delivery {
    case .pending:
        .pending

    case .nodeAccepted:
        .nodeAccepted

    case .deviceReceived:
        .deviceReceived
    }
}

struct ChatDeliveryMarker: View {
    let state: ChatDeliveryMarkerState

    var body: some View {
        marker
            .font(.caption)
            .foregroundStyle(.secondary)
            .fixedSize()
            .accessibilityElement(children: .ignore)
            .accessibilityLabel(Text(state.labelKey))
            .accessibilityIdentifier("chat-delivery-\(state.rawValue)")
            .accessibilityAddTraits(.isImage)
    }

    @ViewBuilder private var marker: some View {
        switch state {
        case .pending:
            Image(systemName: "clock")

        case .nodeAccepted:
            Image(systemName: "checkmark")

        case .deviceReceived:
            Image(systemName: "checkmark.rectangle")

        case .read:
            HStack(spacing: -DesignSpacing.tight) {
                Image(systemName: "checkmark")
                Image(systemName: "checkmark")
            }
        }
    }
}
