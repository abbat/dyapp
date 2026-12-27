extension ChatView {
    func reload() async {
        guard let context = feed.context, !reloading else { return }
        let opening = composer.opening
        reloading = true
        defer { reloading = false }
        repeat {
            let version = feed.version
            let result = await feed.call(context) { try $0.chatThread(peerId: peer) }
            guard !Task.isCancelled, feed.isCurrent(context), composer.opening == opening else {
                return
            }
            switch result {
            case let .success(loaded):
                if history == nil { composer.status = nil }
                history = loaded
                await feed.markRead(peer, in: context)
                await feed.readVerification([peer])

            case let .failure(error):
                if history == nil {
                    composer.status = ChatStatus(
                        key: "chat.loadFailed", details: String(describing: error))
                }
            }
        } while !Task.isCancelled && feed.version != version
    }
}
