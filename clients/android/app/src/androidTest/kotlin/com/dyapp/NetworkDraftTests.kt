package com.dyapp

import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getOrNull
import androidx.compose.ui.test.assertIsEnabled
import androidx.compose.ui.test.assertTextEquals
import androidx.compose.ui.test.hasAnyAncestor
import androidx.compose.ui.test.hasTestTag
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.isEnabled
import androidx.compose.ui.test.junit4.ComposeTestRule
import androidx.compose.ui.test.junit4.v2.createAndroidComposeRule
import androidx.compose.ui.test.onAllNodesWithTag
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
import androidx.compose.ui.test.performSemanticsAction
import androidx.compose.ui.test.performTextClearance
import androidx.compose.ui.test.performTextInput
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Rule
import org.junit.Test
import org.junit.rules.RuleChain
import uniffi.dyapp.setTestNodeIdPowBits
import uniffi.dyapp.setTestProfilePowBits

// The emulator runner's loopback dyappd, as the guest reaches its container.
internal const val LOCAL_NODE = "10.0.2.2:33445"
internal const val CHECK_WAIT_MS = 30_000L
private const val CHECK_TRIES = 3

private fun text(id: Int) = InstrumentationRegistry.getInstrumentation().targetContext.getString(id)

internal fun ComposeTestRule.texts(tag: String) = onAllNodes(hasTestTag(tag)).fetchSemanticsNodes()
    .map { it.config.getOrNull(SemanticsProperties.Text)?.joinToString() }

/** The text inside [tag]; clickable containers require their unmerged descendants. */
internal fun ComposeTestRule.textsIn(tag: String, unmerged: Boolean = false) =
    onAllNodes(hasAnyAncestor(hasTestTag(tag)), useUnmergedTree = unmerged).fetchSemanticsNodes()
        .map { it.config.getOrNull(SemanticsProperties.Text)?.joinToString() }

// A timeout names what the tag and the network check rows showed instead.
internal fun ComposeTestRule.waitForText(tag: String, id: Int) = runCatching {
    waitUntil(CHECK_WAIT_MS) { onAllNodes(hasTestTag(tag) and hasText(text(id))).fetchSemanticsNodes().isNotEmpty() }
}.onFailure { throw AssertionError("$tag shows ${texts(tag)}, rows ${textsIn("seed-rows")}", it) }

private fun ComposeTestRule.checkShows(vararg ids: Int) = ids.any { id ->
    onAllNodes(hasTestTag("network-check-status") and hasText(text(id))).fetchSemanticsNodes().isNotEmpty()
}

/** Runs the check until a result shows; with [retryUnreachable], retries as a user would. */
internal fun ComposeTestRule.checkNetwork(retryUnreachable: Boolean = false, button: String = "check-connection") {
    // The first dial of a cold, software-emulated app can outlast the 5 s check.
    repeat(if (retryUnreachable) CHECK_TRIES else 1) {
        if (checkShows(R.string.network_connected, R.string.network_active)) return@repeat
        awaitNode(hasTestTag(button) and isEnabled()).performSemanticsAction(SemanticsActions.OnClick) { click ->
            check(click()) { "Could not start the network check with $button" }
        }
        runCatching {
            waitUntil(CHECK_WAIT_MS) {
                checkShows(
                    R.string.network_connected,
                    R.string.network_active,
                    R.string.network_activation_failed,
                    R.string.network_activation_failed_settings,
                    R.string.network_unreachable,
                    R.string.network_unreachable_settings,
                    R.string.network_check_failed,
                    R.string.network_check_failed_settings,
                    R.string.network_empty,
                    R.string.network_invalid_address,
                    R.string.network_invalid_address_settings,
                    R.string.network_invalid_name,
                    R.string.network_invalid_name_settings,
                    R.string.network_wrong,
                    R.string.network_wrong_settings
                )
            }
        }.onFailure {
            val enabled = runCatching { onNodeWithTag(button).assertIsEnabled() }.isSuccess
            throw AssertionError(
                "no check result: status ${texts("network-check-status")}, rows ${textsIn("seed-rows")}, " +
                    "seeds ${texts("network-seeds")}, $button enabled $enabled",
                it
            )
        }
    }
}

/** From the app shell, activates the local node as this identity's network in the Network tab. */
internal fun ComposeTestRule.activateLocalNode() {
    // The runner's node carries a cheap test ID, which publish and search skip by default.
    setTestNodeIdPowBits(8u)
    // Its profile minimum is lowered too, and search drops hits below this process's value.
    setTestProfilePowBits(4u)
    // Settings details intentionally hide bottom navigation, including after a cancelled removal.
    settingsRoot()
    awaitNode(hasTestTag("nav-network")).performClick()
    awaitNode(hasTestTag("network-seeds") and isEnabled()).performScrollTo().performTextClearance()
    onNodeWithTag("network-seeds").performTextInput(LOCAL_NODE)
    checkNetwork(retryUnreachable = true, button = "check-and-connect")
    waitForText("network-check-status", R.string.network_active)
}

// Other tests expect no active network, so activated settings never outlive their test.
internal fun forgetNetworks() {
    val context = InstrumentationRegistry.getInstrumentation().targetContext
    for (root in listOf(context.filesDir, context.noBackupFilesDir)) {
        root.walkBottomUp().filter { it.isFile && it.name in setOf("network", "network-draft") }
            .forEach { it.delete() }
    }
}

class NetworkDraftTests {
    val compose = createAndroidComposeRule<MainActivity>()

    // Start past first-launch setup; LockSetupTests cover it.
    @get:Rule
    val rules: RuleChain = RuleChain.outerRule(lockChoice(skipped = true)).around(compose)

    private fun string(id: Int) = compose.activity.getString(id)

    // The automatic form of an identity without an active network; the unlock takes seconds.
    private fun formPeerId(): String {
        compose.passIdentityStep()
        compose.waitUntil(60_000) { compose.onAllNodesWithTag("skip-network").fetchSemanticsNodes().isNotEmpty() }
        compose.onNodeWithTag("app-ready").assertDoesNotExist()
        compose.waitForText("network-status", R.string.network_draft_only)
        return compose.texts("peer-id").single().orEmpty()
    }

    private fun enter(seeds: String, name: String) {
        compose.onNodeWithTag("seeds").performScrollTo().performTextClearance()
        compose.onNodeWithTag("seeds").performTextInput(seeds)
        compose.onNodeWithTag("network-name").performScrollTo().performTextClearance()
        if (name.isNotEmpty()) compose.onNodeWithTag("network-name").performTextInput(name)
    }

    // A restart reopens the same identity on the automatic form with the saved draft.
    private fun reopensDraft(peerId: String, seeds: String, name: String) {
        compose.activityRule.scenario.recreate()
        check(formPeerId() == peerId) { "Peer ID changed on restart" }
        compose.onNode(hasTestTag("seeds") and hasText(seeds)).assertExists()
        compose.onNode(hasTestTag("network-name") and hasText(name)).assertExists()
    }

    // The local node is the last row. Only a timed-out dial of that node can justify a retry.
    private fun checkUntilRows(liveSeed: String, vararg expected: String) {
        val expectedRows = expected.toList()
        val unreachable = "$liveSeed: ${string(R.string.network_row_unreachable)}"
        val retryableRows = expectedRows.dropLast(1) + unreachable
        repeat(CHECK_TRIES) {
            compose.checkNetwork()
            val rows = compose.textsIn("seed-rows")
            if (rows == expectedRows) return
            check(rows == retryableRows) { "Expected $expectedRows, got $rows" }
        }
        error("Local node stayed unreachable: expected $expectedRows, got $retryableRows")
    }

    private fun save(seeds: String, name: String) {
        enter(seeds, name)
        compose.awaitNode(hasTestTag("seeds") and hasText(seeds))
        compose.awaitNode(hasTestTag("network-name") and hasText(name))
        compose.awaitNode(hasTestTag("network-save") and isEnabled())
            .performSemanticsAction(SemanticsActions.OnClick) { click ->
                check(click()) { "Could not start saving the network draft" }
            }
        val saved = string(R.string.network_saved)
        val failed = string(R.string.network_save_failed)
        compose.awaitNode(hasTestTag("network-status") and (hasText(saved) or hasText(failed)))
            .assertTextEquals(saved)
    }

    @Test
    fun savedDraftSurvivesRestartAndFailedRowsBlockContinue() {
        val peerId = formPeerId()
        val seeds = listOf("not an address", "10.0.2.2:1", "$LOCAL_NODE/$OTHER_PEER")
        val seedText = seeds.joinToString("\n")
        try {
            save(seedText, "city")
            reopensDraft(peerId, seedText, "city")

            // An invalid row, a closed port and a wrong pin: nothing connects, Continue stays off.
            checkUntilRows(
                seeds[2],
                "${seeds[0]}: ${string(R.string.network_row_invalid_address)}",
                "${seeds[1]}: ${string(R.string.network_row_unreachable)}",
                "${seeds[2]}: ${string(R.string.network_row_wrong_peer)}",
            )
            compose.waitForText("network-check-status", R.string.network_invalid_address)
            compose.onNodeWithTag("network-continue").assertDoesNotExist()
            compose.onNodeWithTag("check-connection").assertTextEquals(string(R.string.network_retry))

            // The live node under another network name.
            enter(LOCAL_NODE, "city")
            compose.onNodeWithTag("check-connection").assertTextEquals(string(R.string.network_check))
            checkUntilRows(LOCAL_NODE, "$LOCAL_NODE: ${string(R.string.network_row_wrong_network)}")
            compose.waitForText("network-check-status", R.string.network_wrong)
            compose.onNodeWithTag("network-continue").assertDoesNotExist()
        } finally {
            forgetNetworks()
        }
    }

    @Test
    fun retryAndContinueActivateTheNodeAndKeepTheIdentity() {
        val peerId = formPeerId()
        try {
            compose.awaitNode(hasTestTag("seeds") and isEnabled()).performScrollTo().performTextClearance()
            compose.checkNetwork()
            compose.waitForText("network-check-status", R.string.network_empty)
            compose.onNodeWithTag("network-continue").assertDoesNotExist()

            // Nothing listens on port 1, so the check fails until the address is corrected.
            enter("10.0.2.2:1", "")
            compose.checkNetwork()
            compose.waitForText("network-check-status", R.string.network_unreachable)
            compose.onNodeWithTag("network-continue").assertDoesNotExist()
            enter(LOCAL_NODE, "")
            compose.checkNetwork(retryUnreachable = true)
            compose.waitForText("network-check-status", R.string.network_connected)
            compose.onNodeWithTag("network-continue").performScrollTo().assertIsEnabled().performClick()
            compose.waitForText("network-check-status", R.string.network_active)
            compose.onNodeWithTag("skip-network").assertDoesNotExist()
            compose.onNodeWithTag("network-done").performScrollTo().performClick()
            compose.waitUntil(CHECK_WAIT_MS) {
                compose.onAllNodesWithTag("app-ready").fetchSemanticsNodes().isNotEmpty()
            }

            // With an active network a restart lands on Ready with the same identity key.
            compose.activityRule.scenario.recreate()
            compose.waitUntil(60_000) { compose.onAllNodesWithTag("app-ready").fetchSemanticsNodes().isNotEmpty() }
            compose.onNodeWithTag("skip-network").assertDoesNotExist()
            check(compose.shownPeerId() == peerId) { "Peer ID changed after activation" }
        } finally {
            forgetNetworks()
        }
    }

    private companion object {
        // A well-formed Peer ID that no node holds.
        const val OTHER_PEER = "12D3KooW9tJMax94Lrqw7Y5Qw36viGQAS2gTEPQ5Wg1vTk7xPfQs"
    }
}
