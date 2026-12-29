package com.dyapp

import androidx.compose.runtime.Composable
import androidx.compose.ui.platform.LocalConfiguration
import uniffi.dyapp.ChatItem
import java.text.DateFormat
import java.util.Calendar
import java.util.Date
import java.util.TimeZone

private const val GROUP_WINDOW_MS = 15UL * 60UL * 1000UL

internal data class ChatItemKey(
    val kind: String,
    val groupId: List<Byte>,
    val author: String,
    val id: List<Byte>,
)

internal data class ChatDayKey(val year: Int, val dayOfYear: Int)

internal sealed interface ChatRow {
    val key: Any

    data class Day(override val key: ChatDayKey, val sentAtMs: ULong) : ChatRow

    data class Message(
        override val key: ChatItemKey,
        val groupKey: ChatItemKey,
        val item: ChatItem,
        val startsGroup: Boolean,
        val endsGroup: Boolean = false,
    ) : ChatRow
}

private data class ChatItemMetadata(
    val key: ChatItemKey,
    val author: String,
    val sentAtMs: ULong?,
)

private fun ChatItem.metadata(): ChatItemMetadata = when (this) {
    is ChatItem.Text -> ChatItemMetadata(
        ChatItemKey("text", message.groupId.toList(), message.author, message.id.toList()),
        message.author,
        message.sentAtMs,
    )
    is ChatItem.Photo -> ChatItemMetadata(
        ChatItemKey("photo", photo.groupId.toList(), photo.author, photo.id.toList()),
        photo.author,
        photo.sentAtMs,
    )
    is ChatItem.Sticker -> ChatItemMetadata(
        ChatItemKey("sticker", sticker.groupId.toList(), sticker.author, sticker.id.toList()),
        sticker.author,
        sticker.sentAtMs,
    )
}

private fun chatDayKey(sentAtMs: ULong, timeZone: TimeZone): ChatDayKey {
    val calendar = Calendar.getInstance(timeZone).apply { timeInMillis = sentAtMs.toLong() }
    return ChatDayKey(calendar.get(Calendar.YEAR), calendar.get(Calendar.DAY_OF_YEAR))
}

private fun sameGroup(previous: ChatItemMetadata?, current: ChatItemMetadata, timeZone: TimeZone): Boolean {
    val before = previous?.sentAtMs
    val after = current.sentAtMs
    return previous?.author == current.author && before != null && after != null &&
        after >= before && after - before <= GROUP_WINDOW_MS &&
        chatDayKey(before, timeZone) == chatDayKey(after, timeZone)
}

@Composable
internal fun chatDayLabel(sentAtMs: ULong): String {
    val locale = LocalConfiguration.current.locales[0]
    return DateFormat.getDateInstance(DateFormat.MEDIUM, locale).format(Date(sentAtMs.toLong()))
}

@Composable
internal fun chatClock(sentAtMs: ULong?): String? {
    val locale = LocalConfiguration.current.locales[0]
    return sentAtMs?.let { DateFormat.getTimeInstance(DateFormat.SHORT, locale).format(Date(it.toLong())) }
}

internal fun chatPresentationRows(
    items: List<ChatItem>,
    timeZone: TimeZone = TimeZone.getDefault(),
): List<ChatRow> {
    val rows = mutableListOf<ChatRow>()
    var currentGroup: ChatItemKey? = null
    var currentDay: ChatDayKey? = null
    var previous: ChatItemMetadata? = null

    for (item in items) {
        val current = item.metadata()
        val itemDay = current.sentAtMs?.let { chatDayKey(it, timeZone) }
        if (itemDay != null && itemDay != currentDay) {
            rows += ChatRow.Day(itemDay, checkNotNull(current.sentAtMs))
            currentDay = itemDay
            currentGroup = null
            previous = null
        }
        val startsGroup = !sameGroup(previous, current, timeZone)
        if (startsGroup) currentGroup = current.key
        rows += ChatRow.Message(current.key, checkNotNull(currentGroup), item, startsGroup)
        previous = current
    }
    return rows.mapIndexed { index, row ->
        if (row !is ChatRow.Message) return@mapIndexed row
        val next = rows.getOrNull(index + 1)
        row.copy(endsGroup = next !is ChatRow.Message || next.groupKey != row.groupKey)
    }
}
