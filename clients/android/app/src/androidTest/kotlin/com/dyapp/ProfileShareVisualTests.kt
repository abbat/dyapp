package com.dyapp

import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.hasTestTag
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.test.platform.app.InstrumentationRegistry
import com.dyapp.ui.theme.DYAppTheme
import org.junit.Assume.assumeTrue
import org.junit.Rule
import org.junit.Test
import uniffi.dyapp.ChatListPreview
import uniffi.dyapp.ChatPreviewBody
import uniffi.dyapp.ChatRow
import uniffi.dyapp.ChatState
import uniffi.dyapp.ChatSubmission

class ProfileShareVisualTests {
    @get:Rule
    val compose = createComposeRule()
    private val form = ProfileShareForm()
    private val peer = "a".repeat(64)

    private fun row() = ChatRow(
        peerId = peer,
        state = ChatState.OPEN,
        lastMessage = null,
        preview = ChatListPreview(ChatPreviewBody.Empty, false, null),
        unreadCount = 0uL,
        muted = false,
    )

    @Test
    fun capturesProfileShareDialogStates() {
        val arguments = InstrumentationRegistry.getArguments()
        assumeTrue(arguments.getString("profileShareVisual") == "1")
        val width = checkNotNull(arguments.getString("expectedWidth")).toInt()
        val source = checkNotNull(arguments.getString("sourceSha"))
        val target = InstrumentationRegistry.getInstrumentation().targetContext
        compose.waitUntil(10_000) { target.resources.configuration.screenWidthDp == width }
        val states = listOf("empty", "eligible", "sending", "failed", "sent")
        val languages = listOf("en", "ru")
        val output = NativeScreenVisualOutput(source, width, "profile-share-visual", states.size * languages.size)
        val scene = mutableStateOf<NativeScreenVisualScene?>(null)
        showVisualScenes(scene)
        for (language in languages) {
            val context = ownerVisualContext(language, 1f)
            for (state in states) {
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
            applyShareOutcome(state)
            scene.value = frame
        }
        compose.awaitNode(hasTestTag(frame.rootTag)).assertIsDisplayed()
        val ready = when (state) {
            "empty" -> hasText(frame.context.getString(R.string.profile_share_empty))
            "sending" -> hasText(frame.context.getString(R.string.view_sending))
            "failed" -> hasText(frame.context.getString(R.string.chat_send_failed))
            "sent" -> hasTestTag(PROFILE_SHARE_OPEN_CHAT_TAG)
            else -> hasTestTag("profile-share-$peer")
        }
        compose.awaitNode(ready).assertIsDisplayed()
        output.capture(compose, frame, "dialog")
    }

    private fun applyShareOutcome(state: String) {
        if (state == "empty" || state == "eligible") return
        val opening = form.opening
        check(form.admit(opening))
        val result = when (state) {
            "failed" -> Result.failure(IllegalStateException("offline"))
            "sent" -> Result.success(ChatSubmission.Accepted(byteArrayOf(1)))
            "sending" -> return
            else -> error("Unknown share state: $state")
        }
        form.completeSubmission(result, peer, opening)
    }
}
