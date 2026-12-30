package com.dyapp

import uniffi.dyapp.GroupState

internal fun awaitGroupMembership(peer: TestPeer, groupId: ByteArray, signal: String) {
    awaitGroupState(peer, groupId, GroupState.MEMBER, signal)
}

internal fun awaitGroupState(peer: TestPeer, groupId: ByteArray, state: GroupState, signal: String) {
    PeerTransition(signal).await(
        ready = { peer.session.group(groupId)?.state == state },
        advance = { peer.session.receive() },
    )
}

internal fun awaitGroupEpoch(peer: TestPeer, groupId: ByteArray, epoch: ULong) {
    PeerTransition("the approval Commit").await(
        ready = { peer.session.group(groupId)?.epoch ?: 0uL >= epoch },
        advance = { peer.session.receive() },
    )
}
