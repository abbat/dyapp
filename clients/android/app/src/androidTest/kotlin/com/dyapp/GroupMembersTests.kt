package com.dyapp

import android.content.res.Configuration
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.assertTextEquals
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.performClick
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Assert.assertEquals
import org.junit.Assert.assertSame
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import uniffi.dyapp.GroupMemberView
import uniffi.dyapp.GroupRole
import uniffi.dyapp.GroupSource
import uniffi.dyapp.GroupState
import java.util.Locale

class GroupMembersTests {
    @get:Rule
    val compose = createComposeRule()

    @Test
    fun ownerAndAdminActionsFollowTheRoleMatrix() {
        val groupId = ByteArray(16) { 7 }
        val target = testMember("cd".repeat(32), GroupRole.MEMBER)
        val state = GroupWriteState()
        compose.setContent {
            GroupMemberRow(groupId, target, testMember("ab".repeat(32), GroupRole.OWNER), state) {}
        }
        compose.onNodeWithTag("group-remove-${shortPeerId(target.peerId)}").assertIsDisplayed()
        compose.onNodeWithTag("group-role-${shortPeerId(target.peerId)}").assertIsDisplayed()
        compose.onNodeWithTag("group-ban-${shortPeerId(target.peerId)}").assertIsDisplayed()

        compose.setContent {
            GroupMemberRow(groupId, target, testMember("ab".repeat(32), GroupRole.ADMIN), state) {}
        }
        compose.onNodeWithTag("group-remove-${shortPeerId(target.peerId)}").assertIsDisplayed()
        compose.onNodeWithTag("group-role-${shortPeerId(target.peerId)}").assertDoesNotExist()
        compose.onNodeWithTag("group-ban-${shortPeerId(target.peerId)}").assertDoesNotExist()

        compose.setContent { GroupMemberRow(groupId, target, target, state) {} }
        compose.onNodeWithTag("group-remove-${shortPeerId(target.peerId)}").assertDoesNotExist()
    }

    @Test
    fun ownerDemotesTheExactAdmin() {
        val groupId = ByteArray(16) { 7 }
        val target = testMember("cd".repeat(32), GroupRole.ADMIN)
        var selected: GroupMemberActionRequest? = null
        compose.setContent {
            GroupMemberRow(groupId, target, testMember("ab".repeat(32), GroupRole.OWNER), GroupWriteState()) {
                selected = it
            }
        }
        compose.onNodeWithTag("group-role-${shortPeerId(target.peerId)}").performClick()
        assertEquals(GroupMemberOperation.MAKE_MEMBER, selected?.operation)
        assertEquals(target.peerId, selected?.target)
        assertTrue(selected?.groupId?.contentEquals(groupId) == true)
    }

    @Test
    fun confirmationShowsTheFullTargetAndSubmitsOnce() {
        val target = "cd".repeat(32)
        val request = GroupMemberActionRequest(ByteArray(16) { 7 }, target, GroupMemberOperation.REMOVE)
        val state = GroupWriteState()
        state.show(GroupWriteKind.MEMBER)
        val submitted = mutableListOf<GroupMemberActionRequest>()
        compose.setContent { GroupMemberActionEditor(state, request, submitted::add) }
        compose.onNodeWithTag("group-member-target").assertTextEquals(target)
        compose.onNodeWithTag("group-member-confirm").performClick()
        compose.onNodeWithTag("group-member-confirm").performClick()
        assertEquals(1, submitted.size)
        assertSame(request, submitted.single())
        assertTrue(state.busy)
    }

    @Test
    fun confirmationActionIsLocalized() {
        val context = InstrumentationRegistry.getInstrumentation().targetContext.let { base ->
            val configuration = Configuration(base.resources.configuration).apply {
                setLocale(Locale.forLanguageTag("ru"))
            }
            base.createConfigurationContext(configuration)
        }
        val target = "cd".repeat(32)
        val state = GroupWriteState()
        state.show(GroupWriteKind.MEMBER)
        val request = GroupMemberActionRequest(ByteArray(16) { 7 }, target, GroupMemberOperation.BAN)
        compose.setContent {
            LocalizedTestContext(context) { GroupMemberActionEditor(state, request) {} }
        }
        compose.onNodeWithTag("group-member-confirm").assertTextEquals(
            context.getString(R.string.groups_ban_for, shortPeerId(target)),
        )
    }
}

private fun testMember(peerId: String, role: GroupRole) = GroupMemberView(
    peerId = peerId,
    role = role,
    state = GroupState.MEMBER,
    source = GroupSource.ADDED_BY_MEMBER,
    addedBy = null,
    viaLink = null,
    sinceEpoch = 1uL,
    displayName = null,
    photo = null,
)
