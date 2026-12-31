package com.dyapp

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import uniffi.dyapp.ChatItem
import uniffi.dyapp.ChatPhoto
import uniffi.dyapp.ChatSticker
import java.time.Instant
import java.util.TimeZone

class ChatPresentationTests {
    private val zone: TimeZone = TimeZone.getTimeZone("UTC")

    private fun at(value: String) = Instant.parse(value).toEpochMilli().toULong()

    private fun text(author: String, id: Byte, sentAtMs: ULong?) = ChatItem.Text(
        message(author, "message-$id").copy(id = byteArrayOf(id), sentAtMs = sentAtMs),
    )

    private fun photo(id: Byte, sentAtMs: ULong) = ChatItem.Photo(
        ChatPhoto(
            groupId = byteArrayOf(0),
            author = "me",
            id = byteArrayOf(id),
            hlc = 1uL,
            sentAtMs = sentAtMs,
            size = 0uL,
            mime = "image/jpeg",
            preview = byteArrayOf(),
            width = 1u,
            height = 1u,
            unread = false,
            forwarded = false,
            delivery = null,
            reactions = emptyList(),
        ),
    )

    private fun sticker(id: Byte, sentAtMs: ULong) = ChatItem.Sticker(
        ChatSticker(
            groupId = byteArrayOf(0),
            author = "me",
            id = byteArrayOf(id),
            hlc = 1uL,
            sentAtMs = sentAtMs,
            packId = ByteArray(32),
            sha256 = ByteArray(32),
            emoji = "x",
            packName = "pack",
            unread = false,
            delivery = null,
            reactions = emptyList(),
        ),
    )

    @Test
    fun consecutiveMessagesUseAuthorAndFifteenMinuteBoundaries() {
        val rows = chatPresentationRows(
            listOf(
                text("me", 1, at("2026-01-01T14:00:00Z")),
                text("me", 2, at("2026-01-01T14:15:00Z")),
                text("me", 3, at("2026-01-01T14:30:00.001Z")),
                text("peer", 4, at("2026-01-01T14:30:00.002Z")),
                text("me", 5, at("2026-01-01T14:29:00Z")),
            ),
            zone,
        )
        val messages = rows.filterIsInstance<ChatRow.Message>()
        assertEquals(listOf(2, 1, 1, 1), messages.groupBy { it.groupKey }.values.map { it.size })
        assertEquals(listOf(true, false, true, true, true), messages.map { it.startsGroup })
        assertEquals(listOf(false, true, true, true, true), messages.map { it.endsGroup })
    }

    @Test
    fun localDayAndNullTimeNeverInventDatesOrJoinGroups() {
        val rows = chatPresentationRows(
            listOf(
                text("me", 1, at("2026-01-01T23:59:00Z")),
                text("me", 2, at("2026-01-02T00:00:00Z")),
                text("peer", 3, at("2026-01-02T00:00:30Z")),
                text("peer", 4, null),
                text("peer", 5, null),
            ),
            zone,
        )
        assertEquals(2, rows.filterIsInstance<ChatRow.Day>().size)
        assertEquals(5, rows.filterIsInstance<ChatRow.Message>().map { it.groupKey }.distinct().size)
        assertEquals(1, chatPresentationRows(listOf(text("me", 6, null)), zone).size)
    }

    @Test
    fun mixedMediaUsesStableUniqueMessageAndGroupKeys() {
        val timestamp = at("2026-01-01T12:00:00Z")
        val items = listOf(text("me", 1, timestamp), photo(2, timestamp), sticker(3, timestamp))
        val rows = chatPresentationRows(items, zone)
        val messages = rows.filterIsInstance<ChatRow.Message>()
        assertEquals(1, messages.map { it.groupKey }.distinct().size)
        assertEquals(items.size, messages.map { it.key }.distinct().size)
        assertEquals(items, messages.map { it.item })
        assertEquals(rows, chatPresentationRows(items, zone))
        assertTrue(messages.last().endsGroup)
    }
}
