package com.dyapp

import androidx.compose.foundation.layout.Column
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.assertTextEquals
import androidx.compose.ui.test.hasTestTag
import androidx.compose.ui.test.hasText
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
    fun refreshShowsMeasuredTrafficForOnlyTheSelectedIdentity() {
        NativeSlotFixture().use { fixture ->
            val other = fixture.slots.create()
            val owner = fixture.slots.create()
            val context = ownerVisualContext("en", 1f)
            val unavailable = context.getString(R.string.diagnostics_unavailable)
            var active by mutableStateOf(owner)
            compose.setContent {
                LocalizedTestContext(context, 1f) {
                    MaterialTheme { Column { ClientDiagnostics(active) } }
                }
            }

            val refresh = hasTestTag("diagnostics-refresh") and isEnabled()
            compose.awaitNode(refresh)
            assertTraffic(unavailable, unavailable)
            workerTestPolicy()
            publishWorkerPeer(owner)
            val measured = checkNotNull(RustBridge.withChats(owner) { it.clientTraffic() })
            assertTrue(measured.received > 0uL && measured.sent > 0uL)

            compose.awaitNode(refresh).performClick()
            assertTraffic(measured.received.toString(), measured.sent.toString())
            val selected = fixture.slots.choose(other.slot.id) as Opened.Ready
            compose.runOnIdle { active = selected }
            compose.awaitNode(refresh)
            assertTraffic(unavailable, unavailable)
            assertNull(RustBridge.withChats(selected) { it.clientTraffic() })
        }
    }

    private fun assertTraffic(received: String, sent: String) {
        compose.awaitNode(hasTestTag("diagnostics-received") and hasText(received)).assertIsDisplayed()
        compose.awaitNode(hasTestTag("diagnostics-sent") and hasText(sent)).assertIsDisplayed()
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
