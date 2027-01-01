// What the pages and the widgets read and write: the things kept, the calendars, the order of the lists, the search and the voice.
package anarchy.shared.contract

import kotlinx.serialization.Serializable
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject

/** How many things the server gives at a time. */
const val PAGE_OF_THINGS = 100

/** Where a task stands on the board, in the order of the columns. */
val STAGES = listOf("todo", "doing", "waiting", "done")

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
    /** Empty when in none. */
    val list: String = "",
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
    /** The name of who noted it. */
    val madeBy: String = "",
    val conversationId: String? = null,
    val stage: String? = null,
    /** Told again until marked. */
    val insist: Boolean = false,
    /** When a bot calls about it. */
    val ring: String? = null,
    /** How it comes back, when it does. The app only needs to know that it does. */
    val repeat: JsonElement? = null,
    val agentId: String? = null,
    val position: String? = null,
    val progress: Progress? = null,
    /** Why the work of the bot did not finish it. */
    val reason: String? = null,
    /** Nobody's in particular, so everybody's. */
    val owner: String? = null,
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

@Serializable
data class Calendar(
    val id: String,
    val kind: String = "ics",
    val name: String = "",
    val host: String = "",
    val account: String? = null,
    val error: String? = null,
)

/** What a page of days shows. */
@Serializable
data class Agenda(
    val items: List<Item> = emptyList(),
    val events: List<CalendarEvent> = emptyList(),
)

@Serializable
data class Ranked(
    val id: String,
    val pinned: Boolean = false,
)

@Serializable
data class Muted(
    val id: String,
    val until: Long? = null,
)

@Serializable
data class Shelved(
    val id: String,
    val folder: String,
)

/** The order one person gave the lists, and what they took out of them. */
@Serializable
data class Arrangement(
    val bots: List<Ranked> = emptyList(),
    val groups: List<String> = emptyList(),
    val hidden: List<String> = emptyList(),
    val unread: List<String> = emptyList(),
    val muted: List<Muted> = emptyList(),
    val shelved: List<Shelved> = emptyList(),
    /** The apps of the menu. Empty until the person chooses. */
    val apps: List<String> = emptyList(),
    /** What was pinned of what the bots made. */
    val made: List<String> = emptyList(),
    val way: OwnWay = OwnWay(),
)

/** A message with the words searched for, and the piece of it around them. */
@Serializable
data class Found(
    val conversationId: String,
    val projectId: String = "",
    val title: String = "",
    val messageId: String,
    val agentId: String? = null,
    val by: String? = null,
    val at: Long = 0,
    val before: String = "",
    val match: String = "",
    val after: String = "",
)

@Serializable
data class VoicePart(
    val kind: String,
    val bytes: Long = 0,
    val there: Boolean = false,
)

@Serializable
data class VoiceStatus(
    val state: String = "off",
    val parts: List<VoicePart> = emptyList(),
    val done: Long = 0,
    val total: Long = 0,
    val why: String? = null,
    val failed: String? = null,
)

/** What the server understood of a recording, and where it kept it when asked to. */
@Serializable
data class Heard(
    val text: String = "",
    val attachment: Attachment? = null,
)
