package com.dyapp

import androidx.compose.foundation.layout.Column
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.assertIsNotEnabled
import androidx.compose.ui.test.hasTestTag
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.test.platform.app.InstrumentationRegistry
import com.dyapp.ui.theme.DYAppTheme
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assume.assumeTrue
import org.junit.Rule
import org.junit.Test
import uniffi.dyapp.ChatListPreview
import uniffi.dyapp.ChatPreviewBody
import uniffi.dyapp.ChatRow
import uniffi.dyapp.ChatState
import uniffi.dyapp.ChatSubmission

class ProfileShareDialogTests {
    @get:Rule
    val compose = createComposeRule()
    private val form = ProfileShareForm().apply { shown = true }
    private val sent = mutableListOf<String>()
    private var opened by mutableStateOf(emptyList<String>())
    private val peer = "a".repeat(64)

    private fun string(id: Int) =
        InstrumentationRegistry.getInstrumentation().targetContext.getString(id)

    private fun show(rows: List<ChatRow> = emptyList()) = compose.setContent {
        Column {
            TextButton({ error("The background Message action was selected") }) {
                Text(stringResource(R.string.view_message))
            }
            opened.lastOrNull()?.let { Text(it, Modifier.testTag("opened-shared-chat")) }
        }
        if (form.shown) ProfileShareDialog(form, rows, { opened += it }) { sent += it }
    }

    private fun row() = ChatRow(
        peerId = peer,
        state = ChatState.OPEN,
        lastMessage = null,
        preview = ChatListPreview(ChatPreviewBody.Empty, false, null),
        unreadCount = 0uL,
        muted = false,
    )

    @Test
    fun emptyTargetsExplainAndCancelSendsNothing() {
        show()
        compose.onNodeWithText(string(R.string.profile_share_empty)).assertExists()
        compose.onNodeWithText(string(R.string.search_cancel)).performClick()
        compose.runOnIdle {
            assertFalse(form.shown)
            assertEquals(emptyList<String>(), sent)
        }
    }

    @Test
    fun failedSendAllowsRetryAndSuccessOffersNavigation() {
        form.status = ChatStatus(R.string.chat_send_failed, "offline")
        show(listOf(row()))
        compose.onNodeWithText(string(R.string.chat_send_failed)).assertExists()
        compose.onNodeWithTag("profile-share-$peer").performClick()
        compose.runOnIdle {
            assertEquals(listOf(peer), sent)
            val queued = ChatSubmission.Queued(byteArrayOf(2), "offline")
            form.completeSubmission(Result.success(queued), peer, form.opening)
        }
        compose.onNodeWithTag("profile-share-$peer").assertDoesNotExist()
        compose.onNodeWithText(string(R.string.chat_queued)).assertExists()
        openSharedChat()
        compose.runOnIdle {
            assertEquals(listOf(peer), opened)
            assertFalse(form.shown)
        }
    }

    private fun openSharedChat() {
        compose.awaitNode(hasTestTag(PROFILE_SHARE_OPEN_CHAT_TAG)).assertIsDisplayed().performClick()
        compose.awaitNode(hasTestTag("opened-shared-chat"))
        compose.onNodeWithTag(PROFILE_SHARE_OPEN_CHAT_TAG).assertDoesNotExist()
    }

    @Test
    fun capturesProfileShareDialogStates() {
        val arguments = InstrumentationRegistry.getArguments()
        assumeTrue(arguments.getString("profileShareVisual") == "1")
        val width = checkNotNull(arguments.getString("expectedWidth")).toInt()
        val source = checkNotNull(arguments.getString("sourceSha"))
        val target = InstrumentationRegistry.getInstrumentation().targetContext
        compose.waitUntil(10_000) { target.resources.configuration.screenWidthDp == width }
        val output = NativeScreenVisualOutput(source, width, "profile-share-visual", 8)
        val scene = mutableStateOf<NativeScreenVisualScene?>(null)
        showVisualScenes(scene)
        for (language in listOf("en", "ru")) {
            val context = ownerVisualContext(language, 1f)
            for (state in listOf("empty", "eligible", "failed", "sent")) {
                val frame = NativeScreenVisualScene(
                    "profile-share-dialog",
                    "profile-share-$state",
                    context,
                    false,
                    1f,
                )
                captureVisualState(scene, frame, state, output)
            }
        }
        output.finish()
    }

    private fun showVisualScenes(scene: androidx.compose.runtime.MutableState<NativeScreenVisualScene?>) {
        compose.setContent {
            scene.value?.let { frame ->
                key(frame) {
                    LocalizedTestContext(frame.context, frame.fontScale) {
                        DYAppTheme(frame.dark) {
                            val rows = if (frame.screen == "profile-share-empty") emptyList() else listOf(row())
                            ProfileShareDialog(form, rows, {}, {})
                        }
                    }
                }
            }
        }
    }

    private fun captureVisualState(
        scene: androidx.compose.runtime.MutableState<NativeScreenVisualScene?>,
        frame: NativeScreenVisualScene,
        state: String,
        output: NativeScreenVisualOutput,
    ) {
        compose.runOnIdle { scene.value = null }
        compose.waitForIdle()
        compose.runOnIdle {
            form.shown = false
            form.shown = true
            if (state == "failed") form.status = ChatStatus(R.string.chat_send_failed, "offline")
            if (state == "sent") {
                val accepted = ChatSubmission.Accepted(byteArrayOf(1))
                form.completeSubmission(Result.success(accepted), peer, form.opening)
            }
            scene.value = frame
        }
        compose.awaitNode(hasTestTag(frame.rootTag)).assertIsDisplayed()
        val ready = when (state) {
            "empty" -> hasText(frame.context.getString(R.string.profile_share_empty))
            "failed" -> hasText(frame.context.getString(R.string.chat_send_failed))
            "sent" -> hasTestTag(PROFILE_SHARE_OPEN_CHAT_TAG)
            else -> hasTestTag("profile-share-$peer")
        }
        compose.awaitNode(ready).assertIsDisplayed()
        output.capture(compose, frame, "dialog")
    }

    @Test
    fun acceptedCommitmentOpensTheExactTargetAndClosesWithoutAnotherSend() {
        form.completeSubmission(Result.success(ChatSubmission.Accepted(byteArrayOf(1))), peer, form.opening)
        show(listOf(row()))
        openSharedChat()
        compose.runOnIdle {
            assertEquals(listOf(peer), opened)
            assertEquals(emptyList<String>(), sent)
            assertFalse(form.shown)
        }
    }

    @Test
    fun inFlightSendDisablesCancelAndHidesTargets() {
        form.sending = true
        show(listOf(row()))
        compose.onNodeWithText(string(R.string.search_cancel)).assertIsNotEnabled()
        compose.onNodeWithText(string(R.string.view_sending)).assertExists()
        compose.onNodeWithTag("profile-share-$peer").assertDoesNotExist()
    }
}
