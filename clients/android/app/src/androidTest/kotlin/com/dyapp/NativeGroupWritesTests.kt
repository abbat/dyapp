package com.dyapp

import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import uniffi.dyapp.GroupJoinRequest
import uniffi.dyapp.GroupState

/** Drives real three-client group writes through UniFFI and the suite-owned loopback daemon. */
class NativeGroupWritesTests {
    @Test
    fun createInviteApprovalAndMembershipReachRealNativeClients() {
        TestPeer("group-owner").use { owner ->
            TestPeer("group-member").use { member ->
                val groupId = owner.session.createGroupAndSubmit("Team", "Native group", listOf(member.peerId))
                assertEquals(16, groupId.size)
                awaitMembership(member, groupId, "the initial Welcome")
                TestPeer("group-joiner").use { joiner ->
                    exerciseApprovedInvite(owner, member, joiner, groupId)
                }
            }
        }
    }

    private fun exerciseApprovedInvite(owner: TestPeer, member: TestPeer, joiner: TestPeer, groupId: ByteArray) {
        val invite = owner.session.createGroupInvite(groupId, null, null, true).use { it.encode() }
        val requestId = joiner.session.joinGroupInvite(invite)
        assertEquals(16, requestId.size)
        val request = awaitRequest(owner, groupId, requestId)
        val memberEpoch = checkNotNull(member.session.group(groupId)).epoch
        owner.session.approveGroupJoinRequestAndSubmit(request)
        awaitMembership(joiner, groupId, "the approved Welcome")
        awaitEpoch(member, groupId, memberEpoch + 1u)
        assertEquals(groupId.toList(), joiner.session.groups().single().groupId.toList())
        assertTrue(runCatching { joiner.session.createGroupInvite(groupId, null, null, true) }.isFailure)
        assertTrue(runCatching { owner.session.approveGroupJoinRequestAndSubmit(request) }.isFailure)
    }

    private fun awaitMembership(peer: TestPeer, groupId: ByteArray, signal: String) {
        PeerTransition(signal).await(
            ready = { peer.session.group(groupId)?.state == GroupState.MEMBER },
            advance = { peer.session.receive() },
        )
    }

    private fun awaitEpoch(peer: TestPeer, groupId: ByteArray, epoch: ULong) {
        PeerTransition("the approval Commit").await(
            ready = { peer.session.group(groupId)?.epoch ?: 0uL >= epoch },
            advance = { peer.session.receive() },
        )
    }

    private fun awaitRequest(owner: TestPeer, groupId: ByteArray, requestId: ByteArray): GroupJoinRequest {
        var request: GroupJoinRequest? = null
        PeerTransition("the authenticated group join request").await(
            ready = {
                request = owner.session.pendingGroupJoinRequests().firstOrNull {
                    it.groupId.contentEquals(groupId) && it.requestId.contentEquals(requestId)
                }
                request != null
            },
            advance = { owner.session.receive() },
        )
        return checkNotNull(request).also {
            assertArrayEquals(requestId, it.requestId)
            assertEquals(groupId.toList(), it.groupId.toList())
        }
    }
}
