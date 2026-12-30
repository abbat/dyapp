package com.dyapp

import androidx.compose.foundation.layout.Column
import androidx.compose.ui.test.assertContentDescriptionEquals
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.assertIsFocused
import androidx.compose.ui.test.assertIsSelected
import androidx.compose.ui.test.assertTextEquals
import androidx.compose.ui.test.getUnclippedBoundsInRoot
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performTextInput
import androidx.compose.ui.unit.dp
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import uniffi.dyapp.SearchEmployer

class EmployerFilterTests {
    @get:Rule
    val compose = createComposeRule()

    @Test
    fun choicesAndNoticeDriveTheSharedEmployerFilter() {
        val filter = EmployerFilter()
        val context = InstrumentationRegistry.getInstrumentation().targetContext
        compose.setContent {
            Column { EmployerFilterFields(filter) }
        }
        compose.onNodeWithTag("search-employer-notice")
            .assertIsDisplayed()
            .assertTextEquals(context.getString(R.string.search_employer_notice))
        val any = compose.onNodeWithTag("search-employer-any")
        any.assertIsSelected()
        val same = compose.onNodeWithTag("search-employer-same")
        same.performClick().assertIsSelected()
        compose.onNodeWithTag("search-company").performTextInput("Acme; Globex")
        compose.runOnIdle { assertEquals(SearchEmployer.Same("Acme; Globex"), filter.employer()) }
        val exclude = compose.onNodeWithTag("search-employer-exclude")
        exclude.performClick().assertIsSelected()
        compose.onNodeWithTag("search-company-entry").performTextInput("Acme; Inc\nGlobex")
        compose.onNodeWithTag("search-company-add").performClick()
        compose.runOnIdle {
            assertEquals(SearchEmployer.Exclude(listOf("Acme; Inc", "Globex")), filter.employer())
        }
        removeFirstCompanyAndCheckGeometry(context)
        compose.runOnIdle { assertEquals(SearchEmployer.Exclude(listOf("Globex")), filter.employer()) }
        any.performClick().assertIsSelected()
        compose.runOnIdle { assertEquals(SearchEmployer.Any, filter.employer()) }
    }

    private fun removeFirstCompanyAndCheckGeometry(context: android.content.Context) {
        compose.onNodeWithTag("search-company-item-0").assertTextEquals("Acme; Inc")
        val close = compose.onNodeWithTag("search-company-remove-0").assertContentDescriptionEquals(
            context.getString(R.string.search_company_remove, "Acme; Inc")
        )
        val bounds = close.getUnclippedBoundsInRoot()
        assertTrue(bounds.right - bounds.left >= 48.dp)
        assertTrue(bounds.bottom - bounds.top >= 48.dp)
        close.performClick()
        compose.onNodeWithTag("search-company-entry").assertIsFocused()
    }

    private fun employer(kind: EmployerKind, company: String) =
        EmployerFilter().apply {
            this.kind = kind
            this.company = company
        }.employer()

    @Test
    fun aBlankCompanyOrAnyLeavesEveryEmployer() {
        assertEquals(SearchEmployer.Any, employer(EmployerKind.SAME, "  "))
        assertEquals(SearchEmployer.Any, employer(EmployerKind.ANY, "Acme"))
    }

    @Test
    fun unicodeInputUsesTheLinuxCoreContractThroughNativeBindings() {
        assertEquals(SearchEmployer.Any, employer(EmployerKind.SAME, "\uFEFF\u00A0"))
        assertEquals(SearchEmployer.Same("\u0085"), employer(EmployerKind.SAME, "\u0085"))
        assertEquals(SearchEmployer.Any, employer(EmployerKind.EXCLUDE, ""))
    }

    @Test
    fun explicitLegacyImportSplitsSemicolons() {
        val filter = EmployerFilter().apply {
            kind = EmployerKind.EXCLUDE
            entry = "Acme; ;Globex;"
            submit(true)
        }
        assertEquals(SearchEmployer.Exclude(listOf("Acme", "Globex")), filter.employer())
    }
}
