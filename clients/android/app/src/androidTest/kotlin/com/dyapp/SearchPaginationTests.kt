package com.dyapp

import androidx.compose.ui.test.hasTestTag
import androidx.compose.ui.test.junit4.v2.createAndroidComposeRule
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
import androidx.compose.ui.test.performTextInput
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Rule
import org.junit.Test
import org.junit.rules.RuleChain

class SearchPaginationTests {
    private val compose = createAndroidComposeRule<MainActivity>()

    @get:Rule
    val rules: RuleChain = RuleChain.outerRule(lockChoice(skipped = true)).around(compose)

    @Test
    fun continuationKeepsTheOriginalQueryAndOnlyAddsVerifiedResults() {
        val arguments = InstrumentationRegistry.getArguments()
        val address = requireNotNull(arguments.getString("searchPagesNode"))
        val returning = requireNotNull(arguments.getString("returningPeer"))
        val newcomer = requireNotNull(arguments.getString("newcomerPeer"))
        val invalid = requireNotNull(arguments.getString("invalidPeer"))
        compose.skipNetworkEntry()
        try {
            compose.activateLocalNode(address, retryUnreachable = false)
            compose.awaitNode(hasTestTag("nav-search")).performClick()
            compose.awaitNode(hasTestTag("run-search")).performScrollTo().performClick()
            compose.awaitNode(hasTestTag("search-more-results"))
            assertRow("result-1", returning, "DE")
            compose.onNodeWithTag("result-2").assertDoesNotExist()

            // This edit is valid for a new search and must not affect the bound continuation.
            compose.awaitNode(hasTestTag("search-age-min")).performScrollTo().performTextInput("50")
            compose.onNodeWithTag("search-more-results").performScrollTo().performClick()
            compose.awaitNode(hasTestTag("result-2"))

            assertRow("result-1", returning, "FR")
            assertRow("result-2", newcomer, "GB")
            compose.onNodeWithTag("result-3").assertDoesNotExist()
            compose.onNodeWithTag("search-more-results").assertDoesNotExist()
            val failures = compose.textsIn("search-failures")
            check(compose.activity.getString(R.string.search_failure_invalid) in failures) {
                "Missing invalid-record diagnostic for ${shortPeerId(invalid)}: $failures"
            }
        } finally {
            forgetNetworks()
        }
    }

    private fun assertRow(tag: String, peer: String, country: String) {
        val locale = compose.activity.resources.configuration.locales[0]
        val expected = listOf(shortPeerId(peer), countryName(country, locale))
        // The unmerged tree can also contain the avatar's decorative Peer ID initials.
        val labels = compose.textsIn(tag, unmerged = true).filterNotNull()
        check(labels.containsAll(expected)) { "$tag must show $expected; actual labels: $labels" }
    }
}
