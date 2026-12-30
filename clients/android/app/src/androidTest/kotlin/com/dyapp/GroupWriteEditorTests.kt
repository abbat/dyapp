package com.dyapp

import android.content.res.Configuration
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.assertTextEquals
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performTextInput
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import java.util.Locale

class GroupWriteEditorTests {
    @get:Rule
    val compose = createComposeRule()

    @Test
    fun createJoinAddAndInviteFormsAreLocalized() {
        for (language in listOf("en", "ru")) {
            val kinds = listOf(GroupWriteKind.CREATE, GroupWriteKind.JOIN, GroupWriteKind.ADD, GroupWriteKind.INVITE)
            for (kind in kinds) {
                val context = localizedContext(language)
                val state = GroupWriteState()
                state.show(kind)
                compose.setContent {
                    LocalizedTestContext(context) { GroupWriteEditor(state) {} }
                }
                compose.onNodeWithTag("group-action-dialog").assertIsDisplayed()
                compose.onNodeWithTag("group-action-confirm").assertTextEquals(
                    context.getString(
                        when (kind) {
                            GroupWriteKind.CREATE -> R.string.groups_create
                            GroupWriteKind.JOIN -> R.string.groups_join
                            GroupWriteKind.ADD -> R.string.groups_add_member
                            GroupWriteKind.INVITE -> R.string.groups_create_invite
                            GroupWriteKind.MEMBER -> R.string.groups_members
                        },
                    ),
                )
            }
        }
    }

    @Test
    fun createAdmitsTrimmedFieldsAndMembersOnlyOnce() {
        val state = GroupWriteState()
        state.show(GroupWriteKind.CREATE)
        val submitted = mutableListOf<GroupWriteInput>()
        compose.setContent { GroupWriteEditor(state, submitted::add) }
        compose.onNodeWithTag("group-name").performTextInput(" Team ")
        compose.onNodeWithTag("group-description").performTextInput(" Description ")
        compose.onNodeWithTag("group-members").performTextInput("ab cd\nab")
        compose.onNodeWithTag("group-action-confirm").performClick()
        compose.onNodeWithTag("group-action-confirm").performClick()
        val create = submitted.single() as GroupWriteInput.Create
        assertEquals("Team", create.name)
        assertEquals("Description", create.description)
        assertEquals(listOf("ab", "cd", "ab"), create.members)
        assertTrue(state.busy)
    }

    @Test
    fun invalidRequiredFieldsAndMaximumUsesStayInTheirDrafts() {
        val state = GroupWriteState()
        state.show(GroupWriteKind.JOIN)
        compose.setContent { GroupWriteEditor(state) {} }
        compose.onNodeWithTag("group-action-confirm").performClick()
        compose.onNodeWithTag("group-action-validation").assertIsDisplayed()
        compose.onNodeWithTag("group-link").performTextInput("draft")
        compose.runOnIdle { state.show(GroupWriteKind.INVITE) }
        compose.onNodeWithTag("group-max-uses").performTextInput("0")
        compose.onNodeWithTag("group-action-confirm").performClick()
        compose.onNodeWithTag("group-action-validation").assertIsDisplayed()
        compose.onNodeWithTag("group-max-uses").assertTextEquals("0")
    }

    @Test
    fun addMemberRequiresAndAdmitsTheExactPeerId() {
        val state = GroupWriteState()
        state.show(GroupWriteKind.ADD)
        val submitted = mutableListOf<GroupWriteInput>()
        compose.setContent { GroupWriteEditor(state, submitted::add) }
        compose.onNodeWithTag("group-action-confirm").performClick()
        compose.onNodeWithTag("group-action-validation").assertIsDisplayed()
        val peer = "cd".repeat(32)
        compose.onNodeWithTag("group-peer").performTextInput(" $peer ")
        compose.onNodeWithTag("group-action-confirm").performClick()
        assertEquals(peer, (submitted.single() as GroupWriteInput.Add).peerId)
        assertTrue(state.busy)
    }

    @Test
    fun approvalActionIsLocalizedAndInvokesItsExactRequester() {
        val actor = "ab".repeat(32)
        for (language in listOf("en", "ru")) {
            val context = localizedContext(language)
            var approvals = 0
            compose.setContent {
                LocalizedTestContext(context) {
                    GroupApprovalRow(actor, enabled = true) { approvals += 1 }
                }
            }
            compose.onNodeWithTag("group-approve-${shortPeerId(actor)}").assertTextEquals(
                context.getString(R.string.groups_approve_for, shortPeerId(actor)),
            ).performClick()
            assertEquals(1, approvals)
        }
    }

    private fun localizedContext(language: String) =
        InstrumentationRegistry.getInstrumentation().targetContext.let { base ->
            val configuration = Configuration(base.resources.configuration).apply {
                setLocale(Locale.forLanguageTag(language))
            }
            base.createConfigurationContext(configuration)
        }
}
