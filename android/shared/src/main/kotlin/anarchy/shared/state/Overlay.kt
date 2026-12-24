// What was written here and the server has not shown yet, put over what was read of it.
package anarchy.shared.state

import anarchy.shared.contract.Agenda
import anarchy.shared.contract.Agent
import anarchy.shared.contract.Arrangement
import anarchy.shared.contract.CalendarEvent
import anarchy.shared.contract.Command
import anarchy.shared.contract.Item
import anarchy.shared.contract.Muted
import anarchy.shared.contract.Ranked
import anarchy.shared.contract.Shelved
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.booleanOrNull
import java.time.LocalDate
import java.time.LocalDateTime
import java.time.LocalTime
import java.time.ZoneId

/** Something the person wrote. `taken` by the server, it stays until what was read says it too. */
data class Write(
    val command: Command,
    val taken: Boolean = false,
)

private const val HOUR_MS = 3_600_000L

internal fun JsonObject.words(name: String): String? = (get(name) as? JsonPrimitive)?.takeIf { it.isString }?.content

internal fun JsonObject.yes(name: String): Boolean = (get(name) as? JsonPrimitive)?.booleanOrNull == true

private fun JsonObject.part(name: String): JsonObject = get(name) as? JsonObject ?: JsonObject(emptyMap())

/** `YYYY-MM-DD` or `YYYY-MM-DDTHH:MM`: its day, and its hour in milliseconds when it has one. */
private fun moment(date: String): Pair<String?, Long?> {
    if (date.isEmpty()) return null to null
    val (day, hour) = date.substringBefore('T') to date.substringAfter('T', "")
    val at =
        runCatching {
            LocalDateTime
                .of(LocalDate.parse(day), LocalTime.parse(hour))
                .atZone(ZoneId.systemDefault())
                .toInstant()
                .toEpochMilli()
        }.getOrNull()
    return day to at
}

/** The things of the pages, with what was written over them. `bots` turns a name into who it is. */
fun List<Item>.after(
    writes: List<Write>,
    bots: List<Agent>,
): List<Item> =
    writes.fold(this) { items, write ->
        val fields = write.command.fields
        when (write.command.type) {
            "saveItem" -> items.saved(fields.part("item"), bots)
            "moveItem" -> items.moved(fields.words("id"), fields.words("stage"), fields.words("before"))
            "startItem" -> items.moved(fields.words("id"), "doing", null)
            "removeItem" -> items.filterNot { it.id == fields.words("id") }
            "finishItem" -> items.finished(fields.words("id"), fields.yes("done"), fields.words("at"))
            else -> items
        }
    }

private fun List<Item>.saved(
    input: JsonObject,
    bots: List<Agent>,
): List<Item> {
    val id = input.words("id") ?: return this
    val before = find { it.id == id }
    val kind = input.words("kind") ?: before?.kind ?: return this
    val blank = Item(id = id, kind = kind, stage = "todo".takeIf { kind == "task" })
    val date = input.words("date")?.let(::moment)
    val agent = input.words("agent")
    val data =
        (input["data"] as? JsonObject)?.let { written ->
            val kept = before?.data.orEmpty() + written
            JsonObject(kept.filterValues { it !is JsonNull })
        }
    val after =
        (before ?: blank).copy(
            list = input.words("list") ?: before?.list.orEmpty(),
            data = data ?: before?.data ?: JsonObject(emptyMap()),
            title = input.words("title") ?: before?.title.orEmpty(),
            text = input.words("text") ?: before?.text.orEmpty(),
            day = if (date == null) before?.day else date.first,
            dueAt = if (date == null) before?.dueAt else date.second,
            agentId = if (agent == null) before?.agentId else bots.find { it.name == agent }?.id,
        )
    return if (before == null) this + after else map { if (it.id == id) after else it }
}

/** Marked or unmarked: a habit by the day, a medicine by the dose, the rest once and for all. */
private fun List<Item>.finished(
    id: String?,
    done: Boolean,
    at: String?,
): List<Item> =
    map { item ->
        if (item.id != id) {
            item
        } else if (item.kind == "habit" || at != null) {
            val mark = listOfNotNull(LocalDate.now().toString(), at).joinToString(" ")
            val others = (item.data["marks"] as? JsonArray).orEmpty().filterNot { (it as? JsonPrimitive)?.content == mark }
            val marks = if (done) others + JsonPrimitive(mark) else others
            item.copy(data = JsonObject(item.data + ("marks" to JsonArray(marks))))
        } else {
            item.copy(doneAt = if (done) System.currentTimeMillis() else null, stage = item.stage?.let { if (done) "done" else "todo" })
        }
    }

/** A card goes to the stage, ahead of `before` or after the others. */
private fun List<Item>.moved(
    id: String?,
    stage: String?,
    before: String?,
): List<Item> {
    val card = find { it.id == id } ?: return this
    if (stage == null) return this
    val moved = card.copy(stage = stage, doneAt = card.doneAt.takeIf { stage == "done" })
    val others = filterNot { it.id == card.id }
    val at = others.indexOfFirst { it.id == before }
    return if (at < 0) others + moved else others.take(at) + moved + others.drop(at)
}

/** The days of the agenda, with what was written over them. */
fun Agenda.after(
    writes: List<Write>,
    bots: List<Agent>,
): Agenda =
    copy(
        items = items.after(writes, bots),
        events =
            writes.fold(events) { events, write ->
                if (write.command.type != "putEvent") return@fold events
                events.put(write.command.fields.part("event"), write.command.key.orEmpty())
            },
    )

private fun List<CalendarEvent>.put(
    input: JsonObject,
    name: String,
): List<CalendarEvent> {
    val id = input.words("id")
    if (input.yes("remove")) return filterNot { it.id == id }
    val before = find { it.id == id }
    val start = input.words("start")?.let(::moment)
    val end = input.words("end")?.let(::moment)
    val after =
        (before ?: CalendarEvent(id = name, calendar = input.words("calendar").orEmpty())).let { one ->
            val from = start?.second ?: one.startAt
            one.copy(
                title = input.words("title") ?: one.title,
                place = input.words("place") ?: one.place,
                notes = input.words("notes") ?: one.notes,
                day = if (start == null) one.day else start.first.takeIf { start.second == null },
                until = if (start == null) one.until else (end?.first ?: start.first).takeIf { start.second == null },
                startAt = from,
                endAt = end?.second ?: if (start == null) one.endAt else from + HOUR_MS,
            )
        }
    return if (before == null) this + after else map { if (it.id == id) after else it }
}

/** The order of the person, with what they just did to it. */
fun Arrangement.after(writes: List<Write>): Arrangement =
    writes.fold(this) { order, write ->
        val fields = write.command.fields
        val id = fields.words("id") ?: fields.words("agentId").orEmpty()
        when (write.command.type) {
            "arrange" -> order.arranged(fields, id)
            "startMenu" -> {
                val keys = (fields["keys"] as? JsonArray).orEmpty().mapNotNull { (it as? JsonPrimitive)?.content }
                order.copy(apps = keys)
            }
            "mute" -> {
                val others = order.muted.filterNot { it.id == id }
                val silent = fields.words("lasting") != null
                order.copy(muted = if (silent) others + Muted(id) else others)
            }
            "shelve" -> {
                val others = order.shelved.filterNot { it.id == id }
                val folder = fields.words("folderId")
                order.copy(shelved = if (folder == null) others else others + Shelved(id, folder))
            }
            "hide" -> {
                val ids = (fields["agentIds"] as? JsonArray).orEmpty().mapNotNull { (it as? JsonPrimitive)?.content }
                order.copy(hidden = if (fields.yes("hidden")) order.hidden + ids else order.hidden - ids.toSet())
            }
            else -> order
        }
    }

private fun Arrangement.arranged(
    fields: JsonObject,
    id: String,
): Arrangement {
    val pinned = fields.yes("pinned")
    val before = fields.words("before")

    fun <T> List<T>.placed(
        one: T,
        name: (T) -> String,
    ): List<T> {
        val others = filterNot { name(it) == id }
        val at = others.indexOfFirst { name(it) == before }
        return if (at < 0) others + one else others.take(at) + one + others.drop(at)
    }
    return when (fields.words("kind")) {
        "bot" -> copy(bots = bots.placed(Ranked(id, pinned)) { it.id })
        "app" -> copy(apps = if (pinned) apps.placed(id) { it } else apps - id)
        "group" -> copy(groups = if (pinned) groups.placed(id) { it } else groups - id)
        "unread" -> copy(unread = if (pinned) unread - id + id else unread - id)
        else -> this
    }
}
