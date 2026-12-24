// What the pages read and write: the things kept and the calendars.
package anarchy.shared.contract

import kotlinx.serialization.Serializable
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject

/** How many things the server gives at a time. */
const val PAGE_OF_THINGS = 100

@Serializable
data class Progress(
    val done: Int = 0,
    val total: Int = 0,
)

/** A thing kept: a task, a reminder, an appointment, a bill. */
@Serializable
data class Item(
    val id: String,
    val kind: String,
    val title: String = "",
    val text: String = "",
    val data: JsonObject = JsonObject(emptyMap()),
    /** `YYYY-MM-DD`. */
    val day: String? = null,
    /** Only when it has an hour. */
    val dueAt: Long? = null,
    val remindAt: Long? = null,
    val doneAt: Long? = null,
    val version: Int = 0,
    val createdAt: Long = 0,
    val conversationId: String? = null,
    val stage: String? = null,
    /** How it comes back, when it does. The app only needs to know that it does. */
    val repeat: JsonElement? = null,
    val agentId: String? = null,
    val position: String? = null,
    val progress: Progress? = null,
    /** Why the work of the bot did not finish it. */
    val reason: String? = null,
)

/** One time of an event of a calendar. One of whole days has `day` and `until`. */
@Serializable
data class CalendarEvent(
    val id: String,
    val calendarId: String = "",
    val calendar: String = "",
    val title: String = "",
    val place: String? = null,
    val notes: String? = null,
    val startAt: Long = 0,
    val endAt: Long = 0,
    val day: String? = null,
    val until: String? = null,
    val repeats: Boolean = false,
    val editable: Boolean = false,
)

/** What a page of days shows. */
@Serializable
data class Agenda(
    val items: List<Item> = emptyList(),
    val events: List<CalendarEvent> = emptyList(),
)

/** What the server understood of a recording, and where it kept it when asked to. */
@Serializable
data class Heard(
    val text: String = "",
    val attachment: Attachment? = null,
)
