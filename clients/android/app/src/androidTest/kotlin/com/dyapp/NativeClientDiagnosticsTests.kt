package com.dyapp

import androidx.compose.material3.MaterialTheme
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.assertTextEquals
import androidx.compose.ui.test.hasTestTag
import androidx.compose.ui.test.isEnabled
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import java.io.File

class NativeClientDiagnosticsTests {
    @get:Rule
    val compose = createComposeRule()

    @Test
    fun englishDiagnosticsRefresh() = checkRefresh("en")

    @Test
    fun russianDiagnosticsRefresh() = checkRefresh("ru")

    private fun checkRefresh(language: String) {
        NativeSlotFixture().use { fixture ->
            val owner = fixture.slots.create()
            val context = ownerVisualContext(language, 1.3f)
            compose.setContent {
                LocalizedTestContext(context, 1.3f) {
                    MaterialTheme { ClientDiagnostics(owner) }
                }
            }
            val ready = hasTestTag("diagnostics-refresh") and isEnabled()
            val refresh = compose.awaitNode(ready)
            refresh.assertTextEquals(context.getString(R.string.diagnostics_refresh))
            refresh.performClick()
            compose.awaitNode(ready).assertIsDisplayed()
            compose.onNodeWithText(context.getString(R.string.diagnostics_title)).assertIsDisplayed()
        }
    }

    @Test
    fun unusedSlotsHaveNoTrafficAndMeasureTheirOwnDatabase() {
        NativeSlotFixture().use { fixture ->
            val owner = fixture.slots.create()
            val other = fixture.slots.create()
            for (active in listOf(owner, other, owner)) {
                RustBridge.withChats(active) { session ->
                    val database = File(active.slot.dir, "client.db")
                    assertTrue(database.isFile)
                    val measured = listOf(database, File("${database.path}-wal"), File("${database.path}-shm"))
                        .sumOf { it.length() }
                    assertEquals(measured.toULong(), session.messageStoreBytes())
                    assertNull(session.clientTraffic())
                }
            }
        }
    }
}
