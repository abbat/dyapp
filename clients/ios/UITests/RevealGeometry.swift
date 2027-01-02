import Foundation

struct RevealDrag {
    let start: CGPoint
    let end: CGPoint
}

/// The gesture begins on an actual noneditable label and stays in the current visible viewport.
func revealDrag(
    anchors: [CGRect], visible: CGRect, target: CGRect?, above: Bool
) -> RevealDrag? {
    guard !visible.isEmpty else { return nil }
    let down = target.map { $0.midY < visible.midY } ?? above
    let contained = anchors.filter { !$0.isEmpty && visible.contains($0) }
    // A long warning can fill the viewport and leave no complete label to start from.
    let candidates =
        contained.isEmpty
        ? anchors.filter { $0.height > visible.height }
            .map { $0.intersection(visible) }.filter { !$0.isEmpty && !$0.isNull }
        : contained
    let anchor =
        down
        ? candidates.min { $0.midY < $1.midY }
        : candidates.max { $0.midY < $1.midY }
    guard let anchor else { return nil }
    let start = CGPoint(x: anchor.midX, y: anchor.midY)
    let available = down ? visible.maxY - start.y : start.y - visible.minY
    let wanted =
        target.map { frame in
            // Centering a partially exposed row can fling it past the opposite edge with native inertia.
            let clearance = min(frame.height, max(0, visible.height - frame.height)) / 2
            if frame.height <= visible.height {
                return down
                    ? visible.minY - frame.minY + clearance
                    : visible.maxY - frame.maxY - clearance
            }
            return visible.midY - frame.midY
        } ?? available
    let distance = down ? min(wanted, available) : max(wanted, available)
    guard down ? distance > 0 : distance < 0 else { return nil }
    return RevealDrag(start: start, end: CGPoint(x: start.x, y: start.y + distance))
}

func revealFits(_ frame: CGRect, in visible: CGRect) -> Bool {
    guard !frame.isEmpty && !visible.isEmpty else { return false }
    if frame.height > visible.height || frame.width > visible.width {
        return visible.contains(CGPoint(x: frame.midX, y: frame.midY))
    }
    // Separate native snapshots can round the same fractional edge differently.
    return frame.minX >= visible.minX.nextDown && frame.minY >= visible.minY.nextDown
        && frame.maxX <= visible.maxX.nextUp && frame.maxY <= visible.maxY.nextUp
}
