import Foundation

extension ChatView {
    func reload() async {
        guard let context = feed.context, !reloading else { return }
        let opening = composer.opening
        reloading = true
        defer { reloading = false }
        while !Task.isCancelled {
            let version = feed.version
            let result = await feed.call(context) { try $0.chatThread(peerId: peer) }
            guard !Task.isCancelled, feed.isCurrent(context), composer.opening == opening else {
                return
            }
            switch result {
            case let .success(loaded):
                if history == nil { composer.status = nil }
                #if DEBUG && IOS_UI_FIXTURES
                    if ProcessInfo.processInfo.arguments.contains("--ui-test-delivery-evidence") {
                        history = feed.me.map { chatDeliveryEvidence(loaded, me: $0) } ?? loaded
                    } else {
                        history = loaded
                    }
                #else
                    history = loaded
                #endif
                await feed.markRead(peer, in: context)
                await feed.readVerification([peer])

            case let .failure(error):
                if history == nil {
                    composer.status = ChatStatus(
                        key: "chat.loadFailed", details: String(describing: error))
                }
            }
            if feed.version == version { break }
        }
    }
}
