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
import org.junit.rules.TestName
import uniffi.dyapp.profileVisibility
import uniffi.dyapp.setTestNodeIdPowBits
import uniffi.dyapp.setTestProfilePowBits
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit

private val restartPhase: String
    get() = checkNotNull(InstrumentationRegistry.getArguments().getString("publicationRestartPhase"))

/** Invocations have distinct app processes but share the same identity and journal. */
class ProfilePublicationRestartTests {
    private val context get() = InstrumentationRegistry.getInstrumentation().targetContext
    private val compose = createAndroidComposeRule<MainActivity>()
    private val method = TestName()

    @get:Rule
    val rules: RuleChain = RuleChain.outerRule(lockChoice(skipped = true)).around(object : ExternalResource() {
        override fun before() {
            setTestNodeIdPowBits(8u)
            setTestProfilePowBits(4u)
            if (restartPhase == "interrupt") RustBridge.slots(context).create()
        }
    }).around(method).around(compose)

    @Test
    fun savedPublicationSurvivesProcessRestart() {
        when (restartPhase) {
            "interrupt" -> interruptDuringProof()
            "resume" -> verifyRecoveredReadback()
            "reopen" -> verifySinglePublication()
            else -> error("Unknown publication restart phase")
        }
    }

    private fun interruptDuringProof() {
        compose.skipNetworkEntry()
        compose.activateLocalNode()
        compose.openProfileEditor()
        compose.onNodeWithTag("birth-year").performScrollTo().performTextReplacement("1990")
        compose.saveProfile()
        compose.openPublish()
        compose.confirmBoth()
        // The host must stop this process while proof is still running.
        setTestProfilePowBits(257u)
        compose.onNodeWithTag("profile-publish-confirm").performClick()
        compose.awaitNode(hasTestTag("profile-proof-progress"))
        val suite = ProfilePublicationRestartTests::class.java.name
        OwnerVisualProgress(suite, method).completed()
        check(CountDownLatch(1).await(45, TimeUnit.SECONDS)) { "Host did not stop the proving app" }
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
