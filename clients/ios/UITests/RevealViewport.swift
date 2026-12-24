import XCTest

struct RevealAnchor {
    let frame: CGRect
    let identity: String
}

@MainActor
func revealViewport(_ snapshot: (any XCUIElementSnapshot)?) -> CGRect {
    guard let snapshot else { return .zero }
    func first(_ type: XCUIElement.ElementType, in node: any XCUIElementSnapshot) -> (
        any XCUIElementSnapshot
    )? {
        if node.elementType == type, !node.frame.isEmpty, node.frame.intersects(snapshot.frame) {
            return node
        }
        for child in node.children {
            if let match = first(type, in: child) { return match }
        }
        return nil
    }
    // A completed Back can retire the collection between separate exists/frame queries.
    let form = [XCUIElement.ElementType.collectionView, .table, .scrollView]
        .compactMap { first($0, in: snapshot) }.first
    var area = (form?.frame ?? snapshot.frame).intersection(snapshot.frame)
    guard !area.isEmpty else { return .zero }
    if let bar = first(.navigationBar, in: snapshot) {
        area = area.intersection(
            CGRect(
                x: area.minX, y: bar.frame.maxY, width: area.width,
                height: max(0, area.maxY - bar.frame.maxY)))
    }
    guard !area.isEmpty else { return .zero }
    if let keyboard = first(.keyboard, in: snapshot) {
        area = area.intersection(
            CGRect(
                x: area.minX, y: area.minY, width: area.width,
                height: max(0, keyboard.frame.minY - area.minY)))
    }
    return area
}

@MainActor
func nestedSwitchFrame(_ identifier: String, in screen: any XCUIElementSnapshot) -> CGRect? {
    guard let row = switchSnapshot(in: screen, identifier: identifier), row.isEnabled else {
        return nil
    }
    for child in row.children {
        if let control = switchSnapshot(in: child, identifier: nil), control.isEnabled {
            return control.frame
        }
    }
    return nil
}

@MainActor
private func switchSnapshot(
    in node: any XCUIElementSnapshot, identifier: String?
) -> (any XCUIElementSnapshot)? {
    if node.elementType == .switch, identifier == nil || node.identifier == identifier {
        return node
    }
    for child in node.children {
        if let match = switchSnapshot(in: child, identifier: identifier) { return match }
    }
    return nil
}

@MainActor
func visibleButtonFrame(
    _ identifier: String, in screen: any XCUIElementSnapshot
) -> CGRect? {
    func matching(_ node: any XCUIElementSnapshot) -> [any XCUIElementSnapshot] {
        let own = node.elementType == .button && node.identifier == identifier ? [node] : []
        return own + node.children.flatMap(matching)
    }

    let matches = matching(screen)
    guard matches.count == 1, let button = matches.first, button.isEnabled,
        !button.frame.isEmpty, screen.frame.contains(button.frame)
    else { return nil }
    return button.frame
}

/// Read one accessibility snapshot; labels and buttons outside editable subtrees provide default anchors.
@MainActor
func revealAnchors(_ snapshot: (any XCUIElementSnapshot)?, visible: CGRect) -> [RevealAnchor] {
    guard let snapshot else { return [] }
    func labels(_ node: any XCUIElementSnapshot) -> [RevealAnchor] {
        switch node.elementType {
        case .textView, .textField, .secureTextField:
            return []

        case .staticText:
            guard !node.frame.isEmpty && node.frame.intersects(visible) else { return [] }
            return [RevealAnchor(frame: node.frame, identity: "\(node.identifier)|\(node.label)")]

        case .button:
            guard !node.frame.isEmpty && visible.contains(node.frame) else { return [] }
            return [RevealAnchor(frame: node.frame, identity: "\(node.identifier)|\(node.label)")]

        default:
            return node.children.flatMap { labels($0) }
        }
    }
    return labels(snapshot).sorted {
        $0.frame.minY == $1.frame.minY
            ? $0.frame.minX < $1.frame.minX : $0.frame.minY < $1.frame.minY
    }
}
