package com.dyapp

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Surface
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.test.assertTextEquals
import androidx.compose.ui.test.hasTestTag
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.isEnabled
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
import androidx.test.platform.app.InstrumentationRegistry
import com.dyapp.ui.theme.DYAppTheme
import kotlinx.coroutines.runBlocking
import org.junit.Assume.assumeTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TestName
import uniffi.dyapp.MobileDeviceReadState
import uniffi.dyapp.MobileDeviceRowSource
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit

/** Source-bound captures of the production directory with controlled native read results. */
class DeviceDirectoryVisualTests {
    @get:Rule
    val compose = createComposeRule()

    @get:Rule
    val method = TestName()
    private val progress = OwnerVisualProgress(javaClass.name, method)
    private val active = mutableStateOf<Pair<NativeScreenVisualScene, DeviceDirectoryFixture>?>(null)
    private val authentication = DeviceOwnerAuthenticationFixture()

    @Test
    fun capturesDeviceDirectoryReadStates() {
        val arguments = InstrumentationRegistry.getArguments()
        assumeTrue(arguments.getString("devicesVisual") == "1")
        val width = checkNotNull(arguments.getString("expectedWidth")).toInt()
        val source = checkNotNull(arguments.getString("sourceSha"))
        val context = InstrumentationRegistry.getInstrumentation().targetContext
        compose.waitUntil(10_000) { context.resources.configuration.screenWidthDp == width }
        val output = NativeScreenVisualOutput(source, width, "devices-visual", DeviceReadFrame.entries.size * 16)
        installHost()
        for (language in listOf("en", "ru")) {
            for (dark in listOf(false, true)) {
                for (font in listOf(1f, 2f)) captureStates(output, language, dark, font)
            }
        }
        output.finish()
    }

    private fun installHost() = compose.setContent {
        CompositionLocalProvider(LocalDeviceOwnerPrompt provides authentication.prompt) {
            active.value?.let { (scene, fixture) ->
                key(fixture) {
                    LocalizedTestContext(scene.context, scene.fontScale) {
                        DYAppTheme(scene.dark) {
                            Surface(Modifier.fillMaxSize().testTag("devices-visual-root")) {
                                Column(Modifier.verticalScroll(rememberScrollState())) {
                                    DeviceDirectoryScreen(fixture.session)
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    private fun captureStates(output: NativeScreenVisualOutput, language: String, dark: Boolean, font: Float) {
        val context = ownerVisualContext(language, font)
        for (frame in DeviceReadFrame.entries) {
            val root = if (frame.dialog) "disconnect-dialog" else "devices-visual-root"
            val scene = NativeScreenVisualScene(root, frame.screen, context, dark, font)
            capture(output, scene, frame)
            progress.completed()
        }
    }

    private fun capture(output: NativeScreenVisualOutput, scene: NativeScreenVisualScene, frame: DeviceReadFrame) {
        val fixture = DeviceDirectoryFixture()
        val release = CountDownLatch(1)
        fixture.writes.set {
            if (frame == DeviceReadFrame.PENDING) check(release.await(30, TimeUnit.SECONDS))
            check(frame != DeviceReadFrame.PARTIAL) { "Controlled partial revoke" }
        }
        val liveRead = CountDownLatch(1)
        fixture.reads.set { live ->
            if (frame == DeviceReadFrame.LOADING) check(release.await(30, TimeUnit.SECONDS))
            frame.read(fixture).also { if (live) liveRead.countDown() }
        }
        try {
            compose.runOnIdle { active.value = scene to fixture }
            if (frame.waitForLiveRead) {
                compose.waitUntil(10_000) { liveRead.count == 0L && !fixture.session.state.value.busy }
            }
            if (frame.action != null) openRevoke(fixture, frame)
            captureReady(output, scene, frame)
        } finally {
            release.countDown()
            compose.runOnIdle { active.value = null }
            runBlocking { fixture.close() }
        }
    }

    private fun captureReady(output: NativeScreenVisualOutput, scene: NativeScreenVisualScene, frame: DeviceReadFrame) {
        val ready = when (frame) {
            DeviceReadFrame.PARTIAL -> hasTestTag("disconnect-problem")
            DeviceReadFrame.ACKNOWLEDGED -> hasTestTag("devices-completion")
            else -> hasText(scene.context.getString(frame.caption))
        }
        compose.awaitNode(ready)
        val geometry = NativeVisualGeometry(compose, scene.rootTag)
        geometry.first()
        output.capture(compose, scene, "top")
        geometry.check()
        output.capture(compose, scene, "bottom")
    }

    private fun openRevoke(fixture: DeviceDirectoryFixture, frame: DeviceReadFrame) {
        compose.awaitNode(hasTestTag("device-disconnect-2") and isEnabled()).performScrollTo().performClick()
        val target = checkNotNull(fixture.session.state.value.confirmation).target.identifier
        compose.awaitNode(hasTestTag("disconnect-device")).assertTextEquals(target)
        if (frame.action == DeviceVisualAction.SUBMIT) {
            compose.awaitNode(hasTestTag("disconnect-confirm")).performClick()
        }
    }
}

private enum class DeviceVisualAction { OPEN, SUBMIT }

private enum class DeviceReadFrame(
    val screen: String,
    val caption: Int,
    val state: MobileDeviceReadState = MobileDeviceReadState.CACHED,
    val source: MobileDeviceRowSource = MobileDeviceRowSource.SAVED,
    val action: DeviceVisualAction? = null,
) {
    LOADING("devices-loading", R.string.view_loading),
    SAVED("devices-saved", R.string.devices_read_saved),
    VERIFIED(
        "devices-verified",
        R.string.devices_read_verified,
        MobileDeviceReadState.VERIFIED,
        MobileDeviceRowSource.REMOTE
    ),
    VERIFIED_SAVED("devices-verified-saved", R.string.devices_read_verified_saved, MobileDeviceReadState.VERIFIED),
    UNAVAILABLE("devices-unavailable", R.string.devices_read_unavailable, MobileDeviceReadState.UNAVAILABLE),
    NO_PROFILE("devices-no-profile", R.string.devices_read_no_profile, MobileDeviceReadState.NO_PROFILE),
    EMPTY("devices-empty", R.string.devices_read_empty, MobileDeviceReadState.VERIFIED, MobileDeviceRowSource.REMOTE),
    ERROR("devices-error", R.string.devices_read_error),
    CONFIRM("devices-confirm", R.string.devices_disconnect_title, action = DeviceVisualAction.OPEN),
    PENDING("devices-pending", R.string.devices_revoking, action = DeviceVisualAction.SUBMIT),
    PARTIAL("devices-partial", R.string.devices_uncertain, action = DeviceVisualAction.SUBMIT),
    ACKNOWLEDGED("devices-acknowledged", R.string.devices_gone, action = DeviceVisualAction.SUBMIT);

    val dialog: Boolean get() = action != null && this != ACKNOWLEDGED
    val waitForLiveRead: Boolean get() = this != ERROR && this != LOADING

    fun read(fixture: DeviceDirectoryFixture): uniffi.dyapp.MobileDeviceSnapshot {
        check(this != ERROR) { "Controlled saved directory read failure" }
        return fixture.snapshot.copy(
            devices = if (this == EMPTY) emptyList() else fixture.snapshot.devices,
            state = state,
            source = source
        )
    }
}
