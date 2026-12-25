package com.dyapp

import android.os.Build
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.size
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.hasTestTag
import androidx.compose.ui.test.junit4.accessibility.enableAccessibilityChecks
import androidx.compose.ui.test.junit4.v2.createAndroidComposeRule
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
import androidx.compose.ui.unit.dp
import androidx.test.filters.SdkSuppress
import androidx.test.platform.app.InstrumentationRegistry
import com.google.android.apps.common.testing.accessibility.framework.integrations.espresso.AccessibilityViewCheckException
import org.json.JSONArray
import org.json.JSONObject
import org.junit.Rule
import org.junit.Test
import org.junit.rules.RuleChain
import java.io.File

@SdkSuppress(minSdkVersion = 37)
class NativeAccessibilityAuditTests {
    private val compose = createAndroidComposeRule<MainActivity>()
    private val visited = mutableListOf<String>()

    @get:Rule
    val rules: RuleChain = RuleChain.outerRule(lockChoice(skipped = true)).around(compose)

    @Test
    fun productionScreensPassNativeAccessibilityChecks() {
        compose.enableAccessibilityChecks()
        receipt()
        compose.skipNetworkEntry()
        checkpoint("app-ready", "app-ready")
        compose.openSettingsPane("settings-account")
        compose.awaitNode(hasTestTag("lock-settings")).performScrollTo().performClick()
        checkpoint("app-lock", "lock-back")
        compose.onNodeWithTag("lock-back").performClick()
        compose.openProfileEditor()
        checkpoint("profile-editor", "profile-editor")
        compose.onNodeWithTag("nav-chats").performClick()
        checkpoint("chats", "chats")
        compose.onNodeWithTag("nav-search").performClick()
        compose.onNodeWithTag("run-search").performClick()
        compose.awaitNode(hasTestTag("search-retry")).performScrollTo()
        checkpoint("search", "search-retry")
        compose.onNodeWithTag("search-open-network").performClick()
        checkpoint("network", "network-seeds")
        auditSettings()
        check(visited == expectedStates) { "Incomplete native audit: $visited" }
    }

    private fun auditSettings() {
        compose.openSettingsPane()
        checkpoint("settings-root", "settings-root")
        for (tag in listOf(
            "settings-appearance",
            "settings-privacy",
            "settings-notifications",
            "settings-photos",
            "settings-account",
            "settings-about",
        )) {
            compose.openSettingsPane(tag)
            checkpoint(tag, tag)
        }
        compose.openSettingsPane("settings-account", "settings-identities-screen")
        checkpoint("settings-identities", "settings-identities-screen")
    }

    private fun checkpoint(state: String, tag: String) {
        compose.awaitNode(hasTestTag(tag)).assertIsDisplayed()
        visited += state
        println("NATIVE_AUDIT_CHECKPOINT=$state")
        receipt()
    }

    private fun receipt() {
        val context = InstrumentationRegistry.getInstrumentation().targetContext
        val value = JSONObject()
            .put("sdk", Build.VERSION.SDK_INT)
            .put("states", JSONArray(visited))
            .put("complete", visited == expectedStates)
        File(context.filesDir, "accessibility-audit-journey.json").writeText(value.toString(2) + "\n")
    }

    private companion object {
        val expectedStates = listOf(
            "app-ready",
            "app-lock",
            "profile-editor",
            "chats",
            "search",
            "network",
            "settings-root",
            "settings-appearance",
            "settings-privacy",
            "settings-notifications",
            "settings-photos",
            "settings-account",
            "settings-about",
            "settings-identities",
        )
    }
}

@SdkSuppress(minSdkVersion = 37)
class AccessibilityAuditFixtureTests {
    @get:Rule
    val compose = createComposeRule()

    @Test
    fun nativeAuditorRejectsTheSmallTouchTarget() {
        compose.enableAccessibilityChecks()
        val context = InstrumentationRegistry.getInstrumentation().targetContext
        val report = File(context.filesDir, "accessibility-audit-fixture.json")
        report.writeText(observedReceipt(false))
        compose.setContent {
            Box(
                Modifier.size(20.dp).testTag("small-target")
                    .semantics {
                        contentDescription = "Accessibility probe"
                        role = Role.Button
                    }
                    .clickable {}
            )
        }
        var observed = false
        try {
            compose.onNodeWithTag("small-target").performClick()
        } catch (_: AccessibilityViewCheckException) {
            observed = true
        }
        report.writeText(observedReceipt(observed))
        check(observed) { "The native auditor accepted the small touch target" }
    }

    private fun observedReceipt(observed: Boolean): String =
        JSONObject().put("sdk", Build.VERSION.SDK_INT).put("negative_observed", observed)
            .toString(2) + "\n"
}
