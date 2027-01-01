package com.dyapp

import android.content.res.Configuration
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.assertTextEquals
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.longClick
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performTouchInput
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Rule
import org.junit.Test
import uniffi.dyapp.ChatSubmission
import uniffi.dyapp.GroupView
import java.util.Locale
import java.util.concurrent.CopyOnWriteArrayList
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit

class GroupScreenTests {
    @get:Rule
    val compose = createComposeRule()

    private fun source(
        group: GroupView,
        marked: CopyOnWriteArrayList<ByteArray>,
        read: () -> GroupSnapshot = { testGroupSnapshot(group.name).copy(group = group) },
    ) = object : GroupFeedSource {
        override fun read() = read()

        override fun markRead() {
            marked += group.groupId
        }
    }

    private fun present(source: GroupFeedSource, opened: Opened.Ready, group: GroupView, feed: ChatFeed) {
        compose.setContent {
            CompositionLocalProvider(LocalGroupFeedSource provides source) {
                GroupScreen(opened, group, feed, onBack = {})
            }
        }
    }

    @Test
    fun groupContentRendersMessagesEventsAndMentionsInEnglishAndRussian() {
        for (language in listOf("en", "ru")) {
            val base = InstrumentationRegistry.getInstrumentation().targetContext
            val configuration = Configuration(base.resources.configuration).apply {
                setLocale(Locale.forLanguageTag(language))
            }
            val context = base.createConfigurationContext(configuration)
            compose.setContent {
                LocalizedTestContext(context) {
                    GroupContent(testGroupSnapshot("Team"), onBack = {})
                }
            }
            val actor = "ab".repeat(32)
            compose.onNodeWithTag("group-history").assertIsDisplayed()
            compose.onNodeWithText("Team").assertIsDisplayed()
            compose.onNodeWithText("Description").assertIsDisplayed()
            compose.onNodeWithText("hello").assertIsDisplayed()
            compose.onNodeWithTag("group-event").assertTextEquals(
                "${shortPeerId(actor)} ${context.getString(R.string.groups_event_created)}",
            )
            compose.onNodeWithText(context.getString(R.string.groups_mentions)).assertIsDisplayed()
            compose.onNodeWithText(context.getString(R.string.groups_unread_mention)).assertIsDisplayed()
            compose.onAllNodesWithText(shortPeerId(actor)).assertCountEquals(3)
        }
    }

    @Test
    fun groupScreenMarksOnlyTheCurrentSuccessfulSnapshotRead() {
        NativeSlotFixture().use { fixture ->
            val opened = fixture.slots.create()
            val feed = ChatFeed(opened)
            val team = testGroup("Team")
            val other = testGroup("Other").copy(groupId = ByteArray(16) { 8 })
            val started = CountDownLatch(1)
            val release = CountDownLatch(1)
            val marked = CopyOnWriteArrayList<ByteArray>()
            val slow = source(team, marked) {
                started.countDown()
                check(release.await(5, TimeUnit.SECONDS))
                testGroupSnapshot("Team")
            }
            present(slow, opened, team, feed)
            check(started.await(5, TimeUnit.SECONDS))
            present(source(other, marked), opened, other, feed)
            compose.waitUntil(5_000) { marked.size == 1 }
            release.countDown()
            compose.onNodeWithText("Other").assertIsDisplayed()
            check(marked.single().contentEquals(other.groupId))
            compose.setContent {}
        }
    }

    @Test
    fun groupScreenDoesNotMarkFailedSnapshotRead() {
        NativeSlotFixture().use { fixture ->
            val opened = fixture.slots.create()
            val feed = ChatFeed(opened)
            val group = testGroup("Team")
            val marked = CopyOnWriteArrayList<ByteArray>()
            val failed = source(group, marked) {
                GroupSnapshot(group, emptyList(), emptyList(), emptyList(), failed = true)
            }
            present(failed, opened, group, feed)
            compose.onNodeWithText(
                InstrumentationRegistry.getInstrumentation().targetContext.getString(R.string.groups_load_failed),
            ).assertIsDisplayed()
            check(marked.isEmpty())
            compose.setContent {}
        }
    }

    @Test
    fun groupMessageUsesSharedReactionSubmission() {
        val snapshot = testGroupSnapshot("Team")
        val calls = mutableListOf<ReactionTarget>()
        val action: ReactionAction = { target, emoji, removed ->
            check(emoji == THUMBS_UP)
            check(!removed)
            calls += target
            Result.success(ChatSubmission.Accepted(ByteArray(16)))
        }
        compose.setContent {
            GroupContent(snapshot, onBack = {}, onReact = action)
        }
        compose.onNodeWithText("hello").performTouchInput { longClick() }
        compose.onNodeWithContentDescription("Add Thumbs up").performClick()
        compose.waitUntil(5_000) { calls.size == 1 }
        val target = calls.single()
        check(target.groupId.contentEquals(snapshot.group.groupId))
        check(target.id.contentEquals(snapshot.messages.single().id))
        check(target.author == "ab".repeat(32))
    }
}
