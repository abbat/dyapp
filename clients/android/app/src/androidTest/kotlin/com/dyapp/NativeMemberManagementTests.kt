package com.dyapp

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import uniffi.dyapp.GroupRole
import uniffi.dyapp.GroupState

/** Exercises owner/admin/member authority through real native group Commits. */
class NativeMemberManagementTests {
    @Test
    fun addRemoveBanAndRoleChangesReachRealPeersWithExactAuthority() {
        TestPeer("member-owner").use { owner ->
            TestPeer("member-ordinary").use { ordinary ->
                TestPeer("member-admin").use { admin ->
                    exerciseWithAdmin(owner, ordinary, admin)
                }
            }
        }
    }

    private fun exerciseWithAdmin(owner: TestPeer, ordinary: TestPeer, admin: TestPeer) {
        val groupId = owner.session.createGroupAndSubmit(
            "Managed",
            "Native membership",
            listOf(ordinary.peerId, admin.peerId),
        )
        awaitGroupMembership(ordinary, groupId, "the ordinary member Welcome")
        awaitGroupMembership(admin, groupId, "the admin Welcome")
        owner.session.setGroupMemberRoleAndSubmit(groupId, admin.peerId, GroupRole.ADMIN)
        awaitGroupRole(admin, groupId, admin.peerId, GroupRole.ADMIN)
        TestPeer("member-added").use { added ->
            exerciseMembershipChanges(owner, ordinary, admin, added, groupId)
        }
    }

    @Suppress("LongParameterList")
    private fun exerciseMembershipChanges(
        owner: TestPeer,
        ordinary: TestPeer,
        admin: TestPeer,
        added: TestPeer,
        groupId: ByteArray,
    ) {
        admin.session.addGroupMemberAndSubmit(groupId, added.peerId)
        awaitGroupMembership(added, groupId, "the added member Welcome")
        assertRefused { admin.session.setGroupMemberRoleAndSubmit(groupId, added.peerId, GroupRole.ADMIN) }
        assertRefused { added.session.banGroupMemberAndSubmit(groupId, admin.peerId) }
        admin.session.removeGroupMemberAndSubmit(groupId, ordinary.peerId)
        awaitGroupState(ordinary, groupId, GroupState.REMOVED, "the removal Commit")
        assertRefused { added.session.removeGroupMemberAndSubmit(groupId, owner.peerId) }
        owner.session.setGroupMemberRoleAndSubmit(groupId, admin.peerId, GroupRole.MEMBER)
        awaitGroupRole(admin, groupId, admin.peerId, GroupRole.MEMBER)
        val banEpoch = checkNotNull(owner.session.group(groupId)).epoch + 1u
        owner.session.banGroupMemberAndSubmit(groupId, admin.peerId)
        awaitGroupState(admin, groupId, GroupState.BANNED, "the ban Commit")
        awaitGroupEpoch(added, groupId, banEpoch)
        assertEquals(GroupState.MEMBER, added.session.group(groupId)?.state)
        assertRefused { owner.session.removeGroupMemberAndSubmit(groupId, ordinary.peerId) }
    }

    private fun awaitGroupRole(peer: TestPeer, groupId: ByteArray, peerId: String, role: GroupRole) {
        PeerTransition("the role Commit").await(
            ready = {
                peer.session.groupMembers(groupId).any {
                    it.peerId == peerId && it.role == role && it.state == GroupState.MEMBER
                }
            },
            advance = { peer.session.receive() },
        )
    }

    private fun assertRefused(action: () -> Unit) {
        assertTrue(runCatching(action).isFailure)
    }
}
