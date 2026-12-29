import SwiftUI

struct ContactLabel: View {
    let peer: String
    let view: ContactNameView?

    var body: some View {
        let name = view?.name ?? ""
        if name.isEmpty || view?.verified == nil {
            Text(verbatim: name.isEmpty ? "@\(peer.suffix(6))" : name)
        } else {
            let verified = view?.verified == true
            HStack(spacing: DesignSpacing.tight) {
                Text(verbatim: name).fixedSize(horizontal: false, vertical: true)
                Image(systemName: verified ? "checkmark.shield" : "questionmark.shield")
                    .fixedSize()
                Text(verbatim: "@\(peer.suffix(6))").fixedSize()
            }
            .accessibilityElement(children: .ignore)
            .accessibilityLabel(Text(verbatim: contactLabel(peer, view)))
        }
    }
}
