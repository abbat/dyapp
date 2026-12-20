package com.dyapp

import android.content.Context
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.material3.Surface
import androidx.compose.runtime.Composable
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.test.hasTestTag
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.test.platform.app.InstrumentationRegistry
import com.dyapp.ui.theme.DYAppTheme
import org.junit.Assume.assumeTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TestName
import uniffi.dyapp.ChatDelivery
import uniffi.dyapp.ChatHistory
import uniffi.dyapp.ChatLikes
import uniffi.dyapp.ChatState
import uniffi.dyapp.FoundProfile
import uniffi.dyapp.PublicProfileDraft

private const val README_ROOT = "readme-capture"
private const val DEMO_PEER = "demo-alex"
private const val DEMO_OWNER = "demo-sam"

private enum class ReadmeScreen(val frame: String) {
    PROFILE("matched-profile"),
    CHAT("chat"),
}

private class ReadmeScene(val screen: ReadmeScreen, val context: Context, language: String) {
    private val russian = language == "ru"
    val name = if (russian) "\u0410\u043b\u0435\u043a\u0441" else "Alex"
    val about = if (russian) {
        "\u041b\u044e\u0431\u043b\u044e \u0432\u0435\u043b\u043e\u043f\u0440\u043e\u0433\u0443\u043b\u043a\u0438."
    } else {
        "I like bike rides."
    }
    val invitation = if (russian) {
        "\u0412 \u043f\u0430\u0440\u043a \u0432 \u0441\u0443\u0431\u0431\u043e\u0442\u0443?"
    } else {
        "Want to go to the park on Saturday?"
    }
    val reply = if (russian) "\u0414\u0430\u0432\u0430\u0439!" else "Let's go!"
    val metadata = NativeScreenVisualScene(README_ROOT, screen.frame, context, false, 1f)
}

/** Optional native capture of the README scenes with fictional, offline data. */
class ReadmeVisualTests {
    @get:Rule
    val compose = createComposeRule()

    @get:Rule
    val method = TestName()

    private val progress = OwnerVisualProgress(javaClass.name, method)
    private val active = mutableStateOf<ReadmeScene?>(null)

    @Test
    fun capturesMatchedProfileAndConversationInBothLanguages() {
        val arguments = InstrumentationRegistry.getArguments()
        assumeTrue("Run through the README capture phase", arguments.getString("readmeVisual") == "1")
        val source = checkNotNull(arguments.getString("sourceSha"))
        val width = checkNotNull(arguments.getString("expectedWidth")).toInt()
        val context = InstrumentationRegistry.getInstrumentation().targetContext
        compose.waitUntil(10_000) { context.resources.configuration.screenWidthDp == width }
        val languages = listOf("en", "ru")
        val expected = ReadmeScreen.entries.size * languages.size
        val output = NativeScreenVisualOutput(source, width, "readme-visual", expected)
        compose.setContent { active.value?.let { scene -> key(scene) { ReadmeContent(scene) } } }
        for (language in languages) {
            for (screen in ReadmeScreen.entries) {
                val scene = ReadmeScene(screen, ownerVisualContext(language, 1f), language)
                compose.runOnIdle { active.value = scene }
                awaitScene(scene)
                output.capture(compose, scene.metadata, "top")
                progress.completed()
            }
        }
        output.finish()
    }

    private fun awaitScene(scene: ReadmeScene) {
        compose.awaitNode(hasTestTag(README_ROOT))
        when (scene.screen) {
            ReadmeScreen.PROFILE -> {
                compose.awaitNode(hasTestTag("view-match"))
                compose.awaitNode(hasTestTag("preview-name") and hasText(scene.name, substring = true))
            }
            ReadmeScreen.CHAT -> {
                compose.awaitNode(hasText(scene.reply))
                compose.awaitNode(hasText(scene.invitation))
            }
        }
    }
}

@Composable
private fun ReadmeContent(scene: ReadmeScene) {
    LocalizedTestContext(scene.context, 1f) {
        DYAppTheme(false) {
            Surface(Modifier.fillMaxSize().testTag(README_ROOT)) {
                when (scene.screen) {
                    ReadmeScreen.PROFILE -> ReadmeProfile(scene)
                    ReadmeScreen.CHAT -> ReadmeChat(scene)
                }
            }
        }
    }
}

@Composable
private fun ReadmeProfile(scene: ReadmeScene) {
    val form = remember {
        ProfileForm().apply { likes = ChatLikes(ours = true, matched = true, passed = false) }
    }
    val draft = PublicProfileDraft(
        0u, 0u, 0u, 0u, 0u, 0u, 0u, 0u, 0u,
        birthYear = null, birthMonth = null, birthDay = null, country = "", place = "",
        name = scene.name, about = scene.about,
    )
    val found = FoundProfile(DEMO_PEER, draft, emptyList(), emptyList(), 1uL)
    val actions = ProfileActions(R.string.view_back, {}, {})
    ProfileViewContent(DEMO_PEER, false, ProfileLoad.Shown(found), form, actions, {}, {}, {}, onRetry = {})
}

@Composable
private fun ReadmeChat(scene: ReadmeScene) {
    val form = remember { ChatForm(mutableStateOf("")) }
    val history = ChatHistory(
        ChatState.OPEN,
        listOf(
            message(DEMO_PEER, scene.invitation),
            message(DEMO_OWNER, scene.reply, ChatDelivery.DEVICE_RECEIVED).copy(
                id = byteArrayOf(2),
                read = true,
            ),
        ),
        false,
    )
    ChatContent(DEMO_PEER, DEMO_OWNER, history, form, ChatActions({}, {}, {}, {}, {}))
}
