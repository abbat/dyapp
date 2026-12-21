package com.dyapp

import android.accessibilityservice.AccessibilityService.GLOBAL_ACTION_BACK
import android.accessibilityservice.AccessibilityServiceInfo
import android.os.ParcelFileDescriptor
import android.view.accessibility.AccessibilityNodeInfo
import androidx.test.platform.app.InstrumentationRegistry
import java.util.concurrent.LinkedBlockingQueue
import java.util.concurrent.TimeUnit

/** Observes a named AOSP system window in the disposable API 31 guest. */
internal class AppLockSystemPrompt(
    private val packageName: String = "com.android.systemui",
) : AutoCloseable {
    private val instrumentation = InstrumentationRegistry.getInstrumentation()
    private val automation = instrumentation.uiAutomation
    private val events = LinkedBlockingQueue<Unit>(1)
    private val originalFlags = automation.serviceInfo.flags

    init {
        val info = automation.serviceInfo
        info.flags = info.flags or AccessibilityServiceInfo.FLAG_REPORT_VIEW_IDS
        automation.serviceInfo = info
        automation.setOnAccessibilityEventListener { events.offer(Unit) }
    }

    private fun root(): AccessibilityNodeInfo? =
        automation.rootInActiveWindow?.takeIf { it.packageName?.toString() == packageName }

    fun node(id: String): AccessibilityNodeInfo? =
        root()?.findAccessibilityNodeInfosByViewId("$packageName:id/$id")
            ?.singleOrNull { it.isVisibleToUser }

    fun clickText(label: String) = await("Settings action $label") {
        val button = root()?.findAccessibilityNodeInfosByText(label)?.singleOrNull {
            it.text?.toString() == label && it.isVisibleToUser && it.isEnabled && it.isClickable
        }
        button?.performAction(AccessibilityNodeInfo.ACTION_CLICK) == true
    }

    fun clickItem(name: String) = await("system picker item $name") {
        val label = root()?.findAccessibilityNodeInfosByText(name)?.singleOrNull {
            it.isVisibleToUser && it.text?.toString() == name
        }
        val row = label?.let { item ->
            generateSequence(item) { it.parent }.firstOrNull {
                it.packageName?.toString() == packageName && it.isEnabled && it.isVisibleToUser && it.isClickable
            }
        }
        row?.performAction(AccessibilityNodeInfo.ACTION_CLICK) == true
    }

    fun showDocumentNames() {
        var switched = false
        await("DocumentsUI list view") {
            if (node("option_menu_grid") != null) {
                true
            } else {
                if (!switched) {
                    switched = node("option_menu_list")?.performAction(AccessibilityNodeInfo.ACTION_CLICK) == true
                }
                false
            }
        }
    }

    fun awaitNode(id: String) = await("system prompt resource $id") { node(id) != null }

    fun text(id: String): String? = node(id)?.text?.toString()

    fun awaitTextChange(id: String, previous: String?) = await("system prompt rejection") {
        val current = text(id)
        current != null && current.isNotEmpty() && current != previous
    }

    fun back() {
        check(automation.performGlobalAction(GLOBAL_ACTION_BACK))
        await("return to application") {
            automation.rootInActiveWindow?.packageName?.toString() == instrumentation.targetContext.packageName
        }
    }

    fun click(id: String) {
        awaitNode(id)
        check(node(id)?.performAction(AccessibilityNodeInfo.ACTION_CLICK) == true) { "Cannot click $id" }
    }

    fun enterPin(pin: String, field: String = "lockPassword") {
        require(pin.length == 6 && pin.all { it in '0'..'9' })
        await("focused credential input") { node(field)?.isFocused == true }
        val digits = pin.map { "KEYCODE_$it" }.joinToString(" ")
        ParcelFileDescriptor.AutoCloseInputStream(
            automation.executeShellCommand("input keyevent $digits KEYCODE_ENTER"),
        ).use { it.readBytes() }
    }

    fun await(step: String, condition: () -> Boolean) {
        val deadline = System.nanoTime() + TimeUnit.SECONDS.toNanos(30)
        while (!condition()) {
            val remaining = deadline - System.nanoTime()
            check(remaining > 0 && events.poll(remaining, TimeUnit.NANOSECONDS) != null) {
                "Timed out waiting for $step; active package=${automation.rootInActiveWindow?.packageName}"
            }
        }
    }

    override fun close() {
        automation.setOnAccessibilityEventListener(null)
        val info = automation.serviceInfo
        info.flags = originalFlags
        automation.serviceInfo = info
    }
}
