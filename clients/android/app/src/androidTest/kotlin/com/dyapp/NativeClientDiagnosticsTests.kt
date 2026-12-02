package com.dyapp

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File

class NativeClientDiagnosticsTests {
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
