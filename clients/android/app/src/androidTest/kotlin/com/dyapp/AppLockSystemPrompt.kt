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

    fun agreeToFingerprintEnrollment() {
        await("fingerprint consent scroll or agreement") {
            val agree = textButton("I agree")
            val more = textButton("More")
            when {
                agree != null -> {
                    agree.performAction(AccessibilityNodeInfo.ACTION_CLICK)
                }
                more != null -> {
                    more.performAction(AccessibilityNodeInfo.ACTION_CLICK)
                    false
                }
                else -> {
                    node("sud_scroll_view")?.performAction(AccessibilityNodeInfo.ACTION_SCROLL_FORWARD)
                    false
                }
            }
        }
    }

    private fun textButton(label: String): AccessibilityNodeInfo? =
        root()?.findAccessibilityNodeInfosByText(label)?.singleOrNull {
            // Settings exposes the displayed all-caps text of its native footer buttons.
            label.equals(it.text?.toString(), ignoreCase = true) && clickable(it)
        }

    fun clickItem(name: String) = await("system picker item $name") {
        val row = root()?.findAccessibilityNodeInfosByText(name)?.asSequence()
            ?.filter { it.isVisibleToUser && it.text?.toString() == name }
            ?.mapNotNull { label -> generateSequence(label) { it.parent }.firstOrNull(::clickable) }
            ?.distinct()
            ?.singleOrNull()
        row?.performAction(AccessibilityNodeInfo.ACTION_CLICK) == true
    }

    fun clickDescription(description: String) = await("system picker action $description") {
        val button = root()?.visibleNodes()?.singleOrNull {
            it.contentDescription?.toString() == description && clickable(it)
        }
        button?.performAction(AccessibilityNodeInfo.ACTION_CLICK) == true
    }

    private fun clickable(node: AccessibilityNodeInfo): Boolean =
        node.packageName?.toString() == packageName && node.isEnabled && node.isVisibleToUser && node.isClickable

    private fun AccessibilityNodeInfo.visibleNodes(): Sequence<AccessibilityNodeInfo> = sequence {
        if (isVisibleToUser) {
            yield(this@visibleNodes)
            for (index in 0 until childCount) {
                getChild(index)?.let { yieldAll(it.visibleNodes()) }
            }
        }
    }

    fun awaitNode(id: String) = await("system prompt resource $id") { node(id) != null }

    fun awaitNamedNode(id: String, name: String) = await("system resource $id named $name") {
        root()?.findAccessibilityNodeInfosByViewId("$packageName:id/$id")?.any {
            it.isVisibleToUser && it.text?.toString() == name
        } == true
    }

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
                val ids = root()?.visibleNodes()?.mapNotNull { it.viewIdResourceName }?.distinct()?.take(24)
                "Timed out waiting for $step; active package=${automation.rootInActiveWindow?.packageName}; " +
                    "visible IDs=${ids?.joinToString()}"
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
