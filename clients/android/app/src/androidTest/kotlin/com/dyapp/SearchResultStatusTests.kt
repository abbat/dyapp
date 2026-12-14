package com.dyapp

import androidx.compose.foundation.layout.Column
import androidx.compose.material3.MaterialTheme
import androidx.compose.ui.test.assertTextEquals
import androidx.compose.ui.test.hasTestTag
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import uniffi.dyapp.FoundProfile
import uniffi.dyapp.ProfileSearchFailure
import uniffi.dyapp.ProfileSearchResult
import uniffi.dyapp.PublicProfileDraft

class SearchResultStatusTests {
    @get:Rule
    val compose = createComposeRule()

    @Test
    fun partialResultsKeepTheRetryActionInEnglish() = verifyPartial("en")

    @Test
    fun partialResultsKeepTheRetryActionInRussian() = verifyPartial("ru")

    private fun verifyPartial(language: String) {
        val context = ownerVisualContext(language, 1f)
        var retries = 0
        val result = ProfileSearchResult(
            offered = emptyList(),
            profiles = listOf(sampleProfile()),
            partial = true,
            failures = listOf(ProfileSearchFailure.Timeout)
        )
        compose.setContent {
            LocalizedTestContext(context, 1f) {
                MaterialTheme {
                    Column {
                        SearchCompleted(SearchState.Done(result), { retries += 1 }, {}, {})
                    }
                }
            }
        }
        compose.awaitNode(hasTestTag("search-status"))
            .assertTextEquals(context.getString(R.string.search_partial, 1))
        compose.onNodeWithText(context.getString(R.string.search_failure_timeout)).assertExists()
        compose.onNodeWithTag("result-1").assertExists()
        compose.onNodeWithTag("search-again")
            .assertTextEquals(context.getString(R.string.search_again))
            .performClick()
        compose.runOnIdle { assertEquals(1, retries) }
        compose.onNodeWithTag("search-more-results").assertDoesNotExist()
    }

    private fun sampleProfile() = FoundProfile(
        "peer-abcdef",
        PublicProfileDraft(
            0u, 0u, 0u, 0u, 0u, 0u, 0u, 0u, 0u,
            birthYear = null, birthMonth = null, birthDay = null, country = "", place = ""
        ),
        emptyList(),
        emptyList(),
        1uL
    )
}
