package com.dyapp

import androidx.compose.ui.test.junit4.StateRestorationTester
import androidx.compose.ui.test.junit4.v2.createComposeRule
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import java.io.File

class ChatDraftBoundsTests {
    @get:Rule
    val compose = createComposeRule()

    @Test
    fun rejectsOversizedInputAndRestoresLastValidDraft() {
        val restoration = StateRestorationTester(compose)
        lateinit var form: ChatForm
        val owner = Opened.Ready(Slot("draft", File("build/unopened-draft"), SlotState.READY), "owner")
        restoration.setContent { form = rememberChatForm(owner) }
        val exact = "\u0416".repeat(32_768)
        compose.runOnIdle {
            form.updateDraft(exact)
            assertFalse(form.oversizedDraft)
            form.updateDraft(exact + "\u0416")
            assertTrue(form.oversizedDraft)
            form.updateDraft("x".repeat(1_048_576))
            assertTrue(form.oversizedDraft)
            assertEquals(exact, form.draft.value)
            form.updateDraft("short")
            assertFalse(form.oversizedDraft)
            assertEquals("short", form.draft.value)
            form.updateDraft(exact)
        }
        restoration.emulateSavedInstanceStateRestore()
        compose.runOnIdle {
            assertEquals(exact, form.draft.value)
            assertFalse(form.oversizedDraft)
        }
    }
}
