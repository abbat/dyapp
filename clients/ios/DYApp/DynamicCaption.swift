import SwiftUI

struct DynamicCaption: UIViewRepresentable {
    let text: String
    let identifier: String
    var style: UIFont.TextStyle = .caption1

    func makeUIView(context: Context) -> UILabel {
        let label = UILabel()
        label.text = text
        label.font = .preferredFont(forTextStyle: style)
        label.adjustsFontForContentSizeCategory = true
        label.textColor = .label
        label.backgroundColor = .clear
        label.numberOfLines = 0
        label.lineBreakMode = .byWordWrapping
        label.isUserInteractionEnabled = false
        label.accessibilityIdentifier = identifier
        label.setContentHuggingPriority(.required, for: .vertical)
        label.setContentCompressionResistancePriority(.required, for: .vertical)
        return label
    }

    func updateUIView(_ label: UILabel, context: Context) {
        label.text = text
        label.font = .preferredFont(forTextStyle: style)
        label.accessibilityIdentifier = identifier
    }

    func sizeThatFits(
        _ proposal: CGSize, uiView: UILabel, context: Context
    ) -> CGSize? {
        let width =
            proposal.width.isFinite && proposal.width > 0
            ? proposal.width
            : uiView.intrinsicContentSize.width
        uiView.preferredMaxLayoutWidth = width
        uiView.setNeedsLayout()
        uiView.layoutIfNeeded()
        return CGSize(width: width, height: uiView.intrinsicContentSize.height)
    }
}
