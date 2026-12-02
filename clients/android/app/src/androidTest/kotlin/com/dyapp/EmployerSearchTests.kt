package com.dyapp

import androidx.compose.ui.test.junit4.v2.createAndroidComposeRule
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
import androidx.compose.ui.test.performTextInput
import org.junit.Rule
import org.junit.Test
import org.junit.rules.RuleChain

class EmployerSearchTests {
    private val compose = createAndroidComposeRule<MainActivity>()

    @get:Rule
    val rules: RuleChain = RuleChain.outerRule(lockChoice(skipped = true)).around(compose)

    private fun click(tag: String) = compose.onNodeWithTag(tag).performScrollTo().performClick()

    @Test
    fun employerFilterRemovesAndRestoresAProfileWithoutCompany() {
        compose.skipNetworkEntry()
        try {
            compose.activateLocalNode()
            TestPeer("employer-filter").use { peer ->
                val row = compose.onNodeWithText(shortPeerId(peer.peerId), useUnmergedTree = true)
                compose.onNodeWithTag("nav-search").performClick()
                click("run-search")
                compose.checkLocalSample(compose.activity)
                row.assertExists()

                click("search-employer-same")
                compose.onNodeWithTag("search-company").performScrollTo().performTextInput("Acme Corp")
                click("run-search")
                compose.checkLocalSample(compose.activity)
                row.assertDoesNotExist()

                click("search-employer-exclude")
                click("run-search")
                compose.checkLocalSample(compose.activity)
                row.assertExists()
            }
        } finally {
            forgetNetworks()
        }
    }
}
