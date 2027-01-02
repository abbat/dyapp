import SwiftUI

enum CountBadgeStyle {
    case accent
    case neutral
}

struct CountBadge<Value: BinaryInteger>: View {
    let count: Value
    let style: CountBadgeStyle
    @ScaledMetric private var badgeHeight = 24.0

    private var foreground: Color {
        switch style {
        case .accent:
            .white

        case .neutral:
            .primary
        }
    }

    private var background: Color {
        switch style {
        case .accent:
            .accentColor

        case .neutral:
            .secondary.opacity(0.16)
        }
    }

    var body: some View {
        Text(verbatim: String(count))
            .font(.caption.weight(.semibold))
            .foregroundStyle(foreground)
            .padding(.horizontal, count < 10 ? 0 : 6)
            .frame(width: count < 10 ? badgeHeight : nil, height: badgeHeight)
            .frame(minWidth: count < 10 ? nil : badgeHeight * 1.5)
            .background(
                background,
                in: RoundedRectangle(cornerRadius: badgeHeight / 2, style: .continuous))
    }
}
