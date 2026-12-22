package com.dyapp

import android.app.Activity
import android.content.Context
import android.content.Intent
import android.net.Uri
import androidx.activity.compose.LocalActivityResultRegistryOwner
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.material3.Surface
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.hasTestTag
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.isEnabled
import androidx.compose.ui.test.junit4.ComposeContentTestRule
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
import androidx.test.platform.app.InstrumentationRegistry
import com.dyapp.ui.theme.DYAppTheme
import org.junit.Assume.assumeTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TestName
import uniffi.dyapp.ContactVerificationState
import uniffi.dyapp.IdentityKey
import uniffi.dyapp.safetyQrMatrix
import uniffi.dyapp.safetyQrPayload
import java.io.File

private const val SAFETY_ROOT = "safety-visual-root"
private const val SAFETY_COMPARISON = "safety-confirm-dialog"

class ContactSafetyVisualTests {
    @get:Rule
    val compose = createComposeRule()

    @get:Rule
    val method = TestName()
    private val progress = OwnerVisualProgress(javaClass.name, method)
    private val registry = SafetyPickerRegistry()
    private val active = mutableStateOf<SafetyVisualOpening?>(null)

    @Test
    fun capturesContactSafetyStates() {
        val arguments = InstrumentationRegistry.getArguments()
        assumeTrue(arguments.getString("safetyVisual") == "1")
        val width = checkNotNull(arguments.getString("expectedWidth")).toInt()
        val source = checkNotNull(arguments.getString("sourceSha"))
        val target = InstrumentationRegistry.getInstrumentation().targetContext
        compose.waitUntil(10_000) { target.resources.configuration.screenWidthDp == width }
        val output = NativeScreenVisualOutput(source, width, "safety-visual", 7 * 8)
        val contact = SafetyVisualContact(
            IdentityKey.generate().use { it.peerId() },
            IdentityKey.generate().use { it.peerId() },
            IdentityKey.generate().use { it.peerId() },
        )
        installHost()
        for (language in listOf("en", "ru")) {
            for (dark in listOf(false, true)) {
                for (font in listOf(1f, 2f)) {
                    val scene = NativeScreenVisualScene(SAFETY_ROOT, "", ownerVisualContext(language, font), dark, font)
                    captureOpening(output, scene, contact)
                }
            }
        }
        output.finish()
    }

    private fun installHost() = compose.setContent {
        active.value?.let { opening ->
            key(opening) {
                val scene = opening.scene
                LocalizedTestContext(scene.context, scene.fontScale) {
                    DYAppTheme(scene.dark) {
                        CompositionLocalProvider(LocalActivityResultRegistryOwner provides registry) {
                            Surface(Modifier.fillMaxSize().testTag(SAFETY_ROOT)) {
                                LaunchedEffect(opening.state) { opening.state.refresh() }
                                ContactSafetyPage(opening.state, opening.contact.owner, opening.contact.peer) {}
                            }
                        }
                    }
                }
            }
        }
    }

    private fun captureOpening(
        output: NativeScreenVisualOutput,
        scene: NativeScreenVisualScene,
        contact: SafetyVisualContact,
    ) {
        open(scene, contact, newDevice = false)
        click("safety-apply", scene.context, R.string.safety_confirm)
        capture(
            output,
            scene.copy(rootTag = SAFETY_COMPARISON, screen = "safety-compare"),
            hasTestTag("safety-confirm-confirm"),
        )
        compose.awaitNode(hasTestTag("safety-confirm-confirm") and isEnabled()).assertIsDisplayed().performClick()
        captureStatus(output, scene, "verified", R.string.safety_verified)
        click("safety-apply", scene.context, R.string.safety_remove)
        captureStatus(output, scene, "unverified", R.string.safety_unverified)
        captureScans(output, scene, contact)
        open(scene, contact, newDevice = true)
        val notice = hasTestTag("safety-new-device") and hasText(scene.context.getString(R.string.safety_new_device))
        capture(output, scene.copy(screen = "safety-new-device"), notice)
    }

    private fun captureScans(
        output: NativeScreenVisualOutput,
        scene: NativeScreenVisualScene,
        contact: SafetyVisualContact,
    ) {
        val matching = checkNotNull(safetyQrPayload(contact.peer, contact.owner))
        val foreign = checkNotNull(safetyQrPayload(contact.peer, contact.other))
        val invalid = matching.copyOf().apply { this[0] = 0x7f }
        for ((bytes, label, name) in listOf(
            Triple(matching, R.string.safety_match, "matched"),
            Triple(foreign, R.string.safety_foreign, "foreign"),
            Triple(invalid, R.string.safety_invalid, "invalid"),
        )) {
            selectSafetyVisualImage(compose, registry, bytes, scene.context)
            val result = hasTestTag("safety-scan-result") and hasText(scene.context.getString(label))
            capture(output, scene.copy(screen = "safety-$name"), result)
            compose.runOnIdle {
                val state = checkNotNull(active.value?.state?.verification)
                check(!state.verified && !state.newDevice)
            }
        }
    }

    private fun open(scene: NativeScreenVisualScene, contact: SafetyVisualContact, newDevice: Boolean) {
        var current = ContactVerificationState(verified = false, newDevice = newDevice)
        val code = contactSafetyCode(contact.owner, contact.peer)
        val state = ContactSafetyState(
            ContactSafetyCalls(
                read = { current },
                display = { code },
                apply = { action ->
                    current = ContactVerificationState(
                        verified = action == ContactSafetyAction.CONFIRM,
                        newDevice = false,
                    )
                    current
                },
            ),
        )
        compose.runOnIdle { active.value = SafetyVisualOpening(scene, contact, state) }
    }

    private fun captureStatus(
        output: NativeScreenVisualOutput,
        scene: NativeScreenVisualScene,
        name: String,
        label: Int,
    ) {
        val status = hasTestTag("safety-status") and hasText(scene.context.getString(label))
        capture(output, scene.copy(screen = "safety-$name"), status)
    }

    private fun capture(output: NativeScreenVisualOutput, scene: NativeScreenVisualScene, match: SemanticsMatcher) {
        compose.awaitNode(match)
        NativeVisualGeometry(compose, scene.rootTag).check()
        val witness = compose.awaitNode(match)
        if (scene.rootTag != SAFETY_COMPARISON) witness.performScrollTo()
        witness.assertIsDisplayed()
        output.capture(compose, scene, "focus")
        progress.completed()
    }

    private fun click(tag: String, context: Context, label: Int) {
        compose.awaitNode(hasTestTag(tag) and hasText(context.getString(label)) and isEnabled())
            .performScrollTo()
            .assertIsDisplayed()
            .performClick()
    }
}

private fun selectSafetyVisualImage(
    compose: ComposeContentTestRule,
    registry: SafetyPickerRegistry,
    bytes: ByteArray,
    context: Context,
) {
    val before = registry.requests.size
    compose.awaitNode(hasTestTag("safety-scan") and isEnabled()).performScrollTo().performClick()
    compose.waitUntil(CHECK_WAIT_MS) { registry.requests.size > before }
    val image = File.createTempFile("contact-safety-visual-", ".png", context.cacheDir)
    try {
        image.outputStream().use { writeSafetyQrPng(it, checkNotNull(safetyQrMatrix(bytes))) }
        compose.runOnIdle {
            registry.dispatchResult(
                registry.requests.last(),
                Activity.RESULT_OK,
                Intent().setData(Uri.fromFile(image)),
            )
        }
        compose.awaitNode(hasTestTag("safety-scan") and isEnabled())
    } finally {
        check(image.delete())
    }
}

private data class SafetyVisualContact(val owner: String, val peer: String, val other: String)

private data class SafetyVisualOpening(
    val scene: NativeScreenVisualScene,
    val contact: SafetyVisualContact,
    val state: ContactSafetyState,
)
