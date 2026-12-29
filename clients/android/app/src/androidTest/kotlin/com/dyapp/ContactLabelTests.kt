package com.dyapp

import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.State
import androidx.compose.runtime.mutableStateOf
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.test.assertContentDescriptionEquals
import androidx.compose.ui.test.assertTextEquals
import androidx.compose.ui.test.getUnclippedBoundsInRoot
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.unit.Density
import androidx.test.platform.app.InstrumentationRegistry
import com.dyapp.ui.theme.DYAppTheme
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import uniffi.dyapp.ContactNameView

private const val CONTACT_LABEL_TAG = "contact-label"
private const val CONTACT_LABEL_PEER = "peer-abcdef"
private const val CONTACT_LABEL_SEPARATOR = " \u00B7 "

class ContactLabelTests {
    @get:Rule
    val compose = createComposeRule()

    private fun view(name: String, verified: Boolean?) =
        ContactNameView(CONTACT_LABEL_PEER, name, verified, byteArrayOf())

    private fun show(current: State<ContactNameView>, scale: Float = 1f, dark: Boolean = false) =
        compose.setContent {
            CompositionLocalProvider(LocalDensity provides Density(scale, scale)) {
                DYAppTheme(dark) {
                    ContactLabel(CONTACT_LABEL_PEER, current.value, Modifier.testTag(CONTACT_LABEL_TAG))
                }
            }
        }

    private fun assertDescription(name: String, verified: Boolean) {
        val context = InstrumentationRegistry.getInstrumentation().targetContext
        val meaning = context.getString(if (verified) R.string.safety_verified else R.string.safety_unverified)
        compose.onNodeWithTag(CONTACT_LABEL_TAG).assertContentDescriptionEquals(
            "$name$CONTACT_LABEL_SEPARATOR$meaning$CONTACT_LABEL_SEPARATOR${shortPeerId(CONTACT_LABEL_PEER)}"
        )
    }

    @Test
    fun publicLabelsUpdateVerificationAndNameWithoutVisibleProse() {
        val current = mutableStateOf(view("Robin", null))
        show(current)
        compose.onNodeWithTag(CONTACT_LABEL_TAG).assertTextEquals("Robin")
        compose.runOnIdle { current.value = view("Robin", true) }
        assertDescription("Robin", true)
        compose.runOnIdle { current.value = view("Robin", false) }
        assertDescription("Robin", false)
        compose.runOnIdle { current.value = view("Riley", true) }
        assertDescription("Riley", true)
    }

    @Test
    fun missingPublicNameFallsBackWithoutAVerificationClaim() {
        show(mutableStateOf(view("", true)))
        compose.onNodeWithTag(CONTACT_LABEL_TAG).assertTextEquals(shortPeerId(CONTACT_LABEL_PEER))
    }

    @Test
    fun publicMarkerStaysInsideViewportInDarkThemeAtBothFontScales() {
        for (scale in listOf(1f, 2f)) {
            show(mutableStateOf(view("A long public name that wraps", true)), scale, dark = true)
            val bounds = compose.onNodeWithTag(CONTACT_LABEL_TAG).getUnclippedBoundsInRoot()
            val viewport = compose.onRoot().getUnclippedBoundsInRoot()
            assertTrue(bounds.left >= viewport.left)
            assertTrue(bounds.right <= viewport.right)
            assertDescription("A long public name that wraps", true)
        }
    }
}
