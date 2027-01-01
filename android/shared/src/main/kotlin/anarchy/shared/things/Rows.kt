// What one row says of a thing, whatever its kind: one function, so that there is one row
// (web/src/things/describe.ts). The phone draws it, and a watch could.
package anarchy.shared.things

import anarchy.shared.contract.Item
import anarchy.shared.generated.Art
import anarchy.shared.generated.Icons
import anarchy.shared.generated.Kinds
import anarchy.shared.generated.PageWords
import anarchy.shared.generated.Words
import anarchy.shared.glance.money
import java.time.LocalDate
import java.time.format.TextStyle
import java.util.Locale

/** What a row begins with: a box to mark, the first letter of a name or the drawing of the kind. */
sealed interface Lead {
    data class Check(
        val done: Boolean,
    ) : Lead

    data class Letter(
        val letter: String,
        val tone: String,
    ) : Lead

    data class Drawn(
        val icon: Art,
        val tone: String,
    ) : Lead
}

data class RowView(
    val lead: Lead?,
    val title: String,
    val sub: String = "",
    /** A word at the end of the line. */
    val end: String = "",
    val tag: Pair<String, String>? = null,
    /** A habit: how many times of those of the week. */
    val week: Pair<Int, Int>? = null,
)

/** Who looks, to tell what is theirs from what others wrote. */
class Reader(
    val words: Words,
    val pages: PageWords,
    val today: LocalDate,
    val mine: (String) -> Boolean,
    /** Who marked a thing and when, by its id. */
    val marked: Map<String, Pair<String, String>> = emptyMap(),
)

private val LETTER_TONES = listOf("green", "blue", "pink", "violet", "orange")

private fun sentences(vararg parts: String): String = parts.filter { it.isNotEmpty() }.joinToString(". ")

/** The drawing of a kind, or a plain one for what has no screen of its own, such as a task. */
fun lookOf(kind: String): Pair<Art, String> = Kinds[kind]?.let { it.icon to it.tone } ?: (Icons.squareKanban to "field")

private fun drawn(kind: String) = lookOf(kind).let { Lead.Drawn(it.first, it.second) }

private fun birthdayIn(
    birthday: LocalDate,
    today: LocalDate,
): Int {
    var next = birthday.withYear(today.year)
    if (next.isBefore(today)) next = next.plusYears(1)
    return daysUntil(next, today).toInt()
}

private fun Item.dayText(reader: Reader): String = date?.let { dayLabel(reader.words, reader.pages, it, reader.today) }.orEmpty()

private fun contact(
    item: Item,
    reader: Reader,
): RowView {
    val soon = dateOrNull(item.field("birthday").ifEmpty { null })?.let { birthdayIn(it, reader.today) }
    val tone = LETTER_TONES[(item.title.firstOrNull()?.code ?: 0) % LETTER_TONES.size]
    return RowView(
        Lead.Letter(item.title.take(1).uppercase(), tone),
        item.title,
        sentences(item.field("how_known"), if (soon != null && soon <= 30) reader.pages.things_birthdayIn(soon) else ""),
    )
}

private fun parcel(
    item: Item,
    reader: Reader,
): RowView {
    val arrived = item.doneAt != null
    val pages = reader.pages
    val day = item.dayText(reader)
    val at =
        if (day.isEmpty()) {
            ""
        } else if (arrived) {
            pages.things_delivered(day)
        } else {
            pages.things_arrives(day)
        }
    return RowView(
        if (arrived) Lead.Drawn(Icons.packageCheck, "green") else drawn("parcel"),
        item.title,
        sentences(at, item.field("last_state"), if (item.field("from") == "notice") pages.things_fromNotice else ""),
        tag = if (arrived) pages.things_arrived to "green" else pages.things_onTheWay to "blue",
    )
}

private fun upkeep(
    item: Item,
    reader: Reader,
): RowView {
    val km = (item.data["km"] as? kotlinx.serialization.json.JsonPrimitive)?.content?.toDoubleOrNull()?.toInt()
    val day = item.dayText(reader)
    return RowView(
        if (item.field("of") == "car") Lead.Drawn(Icons.car, "orange") else drawn("upkeep"),
        item.title,
        sentences(km?.let(reader.pages::things_atKm).orEmpty(), if (day.isEmpty()) "" else reader.pages.things_on(day)),
    )
}

private fun paid(
    item: Item,
    reader: Reader,
): RowView {
    val used = dateOrNull(item.field("used").ifEmpty { null })
    val month = used?.month?.getDisplayName(TextStyle.FULL, Locale.forLanguageTag(reader.words.language))
    return RowView(
        drawn(item.kind),
        item.title,
        month?.let(reader.pages::things_unusedSince) ?: item.dayText(reader),
        item.amount?.let(reader.words::money).orEmpty(),
    )
}

private fun entry(
    item: Item,
    reader: Reader,
): RowView {
    val done = item.doneAt != null
    val by = item.madeBy
    val added =
        if (reader.mine(by)) {
            item.text
        } else {
            reader.pages.things_added(by) + if (item.text.isEmpty()) "" else ", ${item.text}"
        }
    val marked = reader.marked[item.id]?.takeIf { !reader.mine(it.first) }
    val sub = if (done) marked?.let { "${it.first}, ${it.second.lowercase()}" }.orEmpty() else added
    return RowView(Lead.Check(done), item.title, sub, item.field("quantity"))
}

fun describe(
    item: Item,
    reader: Reader,
): RowView =
    when (item.kind) {
        "entry" -> entry(item, reader)
        "contact" -> contact(item, reader)
        "parcel" -> parcel(item, reader)
        "upkeep" -> upkeep(item, reader)
        "habit" -> RowView(null, item.title, week = item.doneThisWeek(reader.today) to item.timesAWeek)
        "bookmark" -> RowView(drawn("bookmark"), item.title, item.field("summary").ifEmpty { item.field("address") })
        "meal" -> RowView(Lead.Drawn(Icons.utensils, "pink"), item.title, item.dayText(reader))
        "expense", "bill", "subscription" -> paid(item, reader)
        else ->
            RowView(
                drawn(item.kind),
                item.title,
                item.dayText(reader).ifEmpty { if (item.kind in Kinds) "" else reader.pages.things_task },
            )
    }
