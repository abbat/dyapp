package com.dyapp

import androidx.compose.ui.test.junit4.v2.createAndroidComposeRule
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
import androidx.compose.ui.test.performTextInput
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Rule
import org.junit.Test
import org.junit.rules.RuleChain

class EmployerSearchTests {
    private val compose = createAndroidComposeRule<MainActivity>()

    @get:Rule
    val rules: RuleChain = RuleChain.outerRule(lockChoice(skipped = true)).around(compose)

    private fun click(tag: String) = compose.onNodeWithTag(tag).performScrollTo().performClick()

    @Test
    fun employerFilterRemovesAndRestoresAProfileWithLiteralPunctuation() {
        val arguments = InstrumentationRegistry.getArguments()
        val address = requireNotNull(arguments.getString("searchPagesNode"))
        val returning = requireNotNull(arguments.getString("returningPeer"))
        val row = compose.onNodeWithText(shortPeerId(returning), useUnmergedTree = true)
        compose.skipNetworkEntry()
        try {
            compose.activateLocalNode(address, retryUnreachable = false)
            compose.onNodeWithTag("nav-search").performClick()
            click("run-search")
            compose.checkLocalSample(compose.activity)
            row.assertExists()

            click("search-employer-exclude")
            compose.onNodeWithTag("search-company-entry").performScrollTo().performTextInput("Acme; Inc")
            click("search-company-add")
            click("run-search")
            compose.checkLocalSample(compose.activity)
            row.assertDoesNotExist()

            click("search-company-remove-0")
            click("run-search")
            compose.checkLocalSample(compose.activity)
            row.assertExists()
        } finally {
            forgetNetworks()
        }
    }
}
