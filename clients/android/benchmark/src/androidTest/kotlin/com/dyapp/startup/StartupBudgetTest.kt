package com.dyapp.startup

import android.annotation.SuppressLint
import android.content.Intent
import android.os.SystemClock
import androidx.benchmark.macro.StartupMode
import androidx.benchmark.macro.StartupTimingMetric
import androidx.benchmark.macro.junit4.MacrobenchmarkRule
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import androidx.test.uiautomator.By
import androidx.test.uiautomator.UiDevice
import androidx.test.uiautomator.UiObject2
import androidx.test.uiautomator.UiScrollable
import androidx.test.uiautomator.UiSelector
import androidx.test.uiautomator.Until
import org.json.JSONArray
import org.json.JSONObject
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import java.io.File

@RunWith(AndroidJUnit4::class)
class StartupBudgetTest {
    @get:Rule
    val benchmark = MacrobenchmarkRule()

    private val instrumentation = InstrumentationRegistry.getInstrumentation()
    private val device = UiDevice.getInstance(instrumentation)

    @SuppressLint("EMULATOR")
    @Test
    fun coldReleaseStartsReachTheReadyIdentity() {
        prepareFixture()
        val samples = measureStarts()
        val directory = instrumentation.targetContext.getExternalFilesDir(null)
            ?: error("Benchmark external files directory is unavailable")
        File(directory, "cold-start-samples.json").writeText(samples.toString())
    }

    private fun measureStarts(): JSONArray {
        val samples = JSONArray()
        benchmark.measureRepeated(
            packageName = APP_PACKAGE,
            metrics = listOf(StartupTimingMetric()),
            iterations = 10,
            startupMode = StartupMode.COLD,
            setupBlock = {
                check(device.executeShellCommand("pidof $APP_PACKAGE").isBlank()) {
                    "Previous app process is still running"
                }
            },
        ) {
            device.executeShellCommand("logcat -c")
            startActivityAndWait(launchIntent())
            val firstFrame = SystemClock.elapsedRealtimeNanos()
            awaitControl("app-ready")
            val renderedReady = SystemClock.elapsedRealtimeNanos()
            samples.put(
                JSONObject()
                    .put("warmup", samples.length() == 0)
                    .put("previous_process_terminated", true)
                    .put("process_start_ns", processStart())
                    .put("first_frame_observed_ns", firstFrame)
                    .put("rendered_ready_ns", renderedReady),
            )
        }
        return samples
    }

    private fun prepareFixture() {
        device.executeShellCommand("pm clear $APP_PACKAGE")
        instrumentation.startActivitySync(launchIntent())
        click("lock-skip")
        click("create-identity")
        awaitControl("seeds").text = LOCAL_NODE
        click("check-connection")
        check(awaitControl("network-continue").isEnabled) { "Local node was not connected" }
        click("network-continue")
        click("network-done")
        awaitControl("app-ready")
        device.executeShellCommand("am force-stop $APP_PACKAGE")
    }

    private fun launchIntent() = Intent(Intent.ACTION_MAIN).apply {
        addCategory(Intent.CATEGORY_LAUNCHER)
        setClassName(APP_PACKAGE, "com.dyapp.MainActivity")
        addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        putExtra("com.dyapp.STARTUP_MEASUREMENT", true)
    }

    private fun awaitControl(id: String): UiObject2 {
        val selector = By.res(APP_PACKAGE, id)
        return checkNotNull(device.wait(Until.findObject(selector), TIMEOUT_MS)) { "Missing $id" }
    }

    private fun click(id: String) {
        val scrollable = UiScrollable(UiSelector().scrollable(true))
        if (scrollable.exists()) {
            runCatching { scrollable.scrollIntoView(UiSelector().res(APP_PACKAGE, id)) }
        }
        awaitControl(id).click()
    }

    private fun processStart(): Long {
        val log = device.executeShellCommand("logcat -d -s DYAPP_STARTUP:I")
        val match = Regex("process_start_ns=(\\d+)").find(log)
        return match?.groupValues?.get(1)?.toLong() ?: error("No process start record: $log")
    }

    private companion object {
        const val APP_PACKAGE = "com.dyapp"
        const val LOCAL_NODE = "10.0.2.2:33445"
        const val TIMEOUT_MS = 30_000L
    }
}
