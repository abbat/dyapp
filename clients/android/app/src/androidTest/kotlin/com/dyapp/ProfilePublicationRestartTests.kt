package com.dyapp

import androidx.compose.ui.test.assertTextEquals
import androidx.compose.ui.test.hasTestTag
import androidx.compose.ui.test.junit4.v2.createAndroidComposeRule
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
import androidx.compose.ui.test.performTextReplacement
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Rule
import org.junit.Test
import org.junit.rules.ExternalResource
import org.junit.rules.RuleChain
import uniffi.dyapp.profileVisibility
import uniffi.dyapp.setTestNodeIdPowBits
import uniffi.dyapp.setTestProfilePowBits

private val restartPhase: String
    get() = checkNotNull(InstrumentationRegistry.getArguments().getString("publicationRestartPhase"))

/** Invocations have distinct app processes but share the same identity and journal. */
class ProfilePublicationRestartTests {
    private val context get() = InstrumentationRegistry.getInstrumentation().targetContext
    private val compose = createAndroidComposeRule<MainActivity>()

    @get:Rule
    val rules: RuleChain = RuleChain.outerRule(lockChoice(skipped = true)).around(object : ExternalResource() {
        override fun before() {
            setTestNodeIdPowBits(8u)
            setTestProfilePowBits(4u)
            if (restartPhase == "queue") RustBridge.slots(context).create()
        }
    }).around(compose)

    @Test
    fun savedPublicationSurvivesProcessRestart() {
        when (restartPhase) {
            "queue" -> queueWithoutNetwork()
            "resume" -> verifyRecoveredReadback()
            "reopen" -> verifySinglePublication()
            else -> error("Unknown publication restart phase")
        }
    }

    private fun queueWithoutNetwork() {
        compose.skipNetworkEntry()
        compose.openProfileEditor()
        compose.onNodeWithTag("birth-year").performScrollTo().performTextReplacement("1990")
        compose.saveProfile()
        compose.openPublish()
        compose.confirmBoth()
        compose.expectOfflinePublicationRefusal(context.getString(R.string.profile_publish_error_not_connected))
        compose.onNodeWithTag("profile-cancel").performClick()
        compose.activateLocalNode()
        val opened = RustBridge.slots(context).open() as Opened.Ready
        check(RustBridge.withChats(opened) { it.pendingPublicationId() } != null)
    }

    private fun verifyRecoveredReadback() {
        compose.awaitNode(hasTestTag("app-ready"))
        compose.openProfileEditor()
        val readback = "profile-published-readback"
        compose.waitUntil(READBACK_WAIT_MS) {
            compose.onAllNodes(hasTestTag(readback)).fetchSemanticsNodes().isNotEmpty()
        }
        val expected = context.getString(R.string.profile_published_version, "1")
        compose.onNodeWithTag(readback).performScrollTo().assertTextEquals(expected)
    }

    private fun verifySinglePublication() {
        compose.awaitNode(hasTestTag("app-ready"))
        val opened = RustBridge.slots(context).open() as Opened.Ready
        check(RustBridge.withChats(opened) { it.resumeProfilePublication() } == null) {
            "The completed job was still dispatchable"
        }
        check(RustBridge.withKey(opened) { dir, key -> profileVisibility(dir, key).version } == 1uL) {
            "The profile version advanced past its single publication"
        }
    }
}
