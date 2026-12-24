// What the things say of a day: the doses, the days of a habit, what the menu of the week lacks and
// what comes next. The same rules of the pages of the web (web/src/things), with nothing of a screen.
package anarchy.shared.things

import anarchy.shared.contract.Agenda
import anarchy.shared.contract.Item
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.longOrNull
import java.time.DayOfWeek
import java.time.Instant
import java.time.LocalDate
import java.time.LocalTime
import java.time.ZoneId
import java.time.temporal.TemporalAdjusters

private const val MENU_DAYS = 7L

private fun JsonObject.words(name: String): String = (get(name) as? JsonPrimitive)?.takeIf { it.isString }?.content.orEmpty()

private fun JsonObject.list(name: String): List<String> = (get(name) as? JsonArray).orEmpty().mapNotNull { (it as? JsonPrimitive)?.content }

private fun JsonObject.number(name: String): Long? = (get(name) as? JsonPrimitive)?.longOrNull

fun Item.field(name: String): String = data.words(name)

val Item.marks: List<String> get() = data.list("marks")

val Item.date: LocalDate? get() = day?.let(LocalDate::parse)

class Money(
    val cents: Long,
    val currency: String,
)

val Item.amount: Money?
    get() {
        val money = data["amount"] as? JsonObject ?: return null
        return Money(money.number("cents") ?: return null, money.words("currency"))
    }

class Dose(
    val time: String,
    val taken: Boolean,
)

/** The times of day of a medicine, each with whether today's was marked. */
fun Item.doses(today: LocalDate): List<Dose> = data.list("times").sorted().map { Dose(it, "$today $it" in marks) }

/** The times of a habit from Monday of this week. */
fun Item.doneThisWeek(today: LocalDate): Int {
    val monday = today.with(TemporalAdjusters.previousOrSame(DayOfWeek.MONDAY))
    return marks.count { runCatching { LocalDate.parse(it.take(10)) }.getOrNull()?.let { day -> !day.isBefore(monday) } == true }
}

fun Item.doneOn(today: LocalDate): Boolean = today.toString() in marks

val Item.timesAWeek: Int get() = data.number("per_week")?.toInt() ?: 1

private const val UNITS =
    "pacotes?|packs?|litros?|l|kg|g|un|unidades?|caixas?|boxes?|latas?|cans?|garrafas?|bottles?|dúzias?|dozen"

private val QUANTITY =
    Regex(
        "^(\\d+(?:[.,]\\d+)?\\s*(?:$UNITS)?)" +
            "\\s+(?:de |of )?(.+)$",
        RegexOption.IGNORE_CASE,
    )

private fun named(written: String): String {
    val text = written.trim()
    return (QUANTITY.find(text)?.groupValues?.get(2) ?: text).lowercase()
}

/**
 * The ingredients of the meals of the week, each once, that the list of shopping neither holds nor
 * had marked. A meal without a day counts.
 */
fun missingFor(
    meals: List<Item>,
    list: List<Item>,
    today: LocalDate,
): List<String> {
    val last = today.plusDays(MENU_DAYS - 1)
    val had = list.map { named(it.title) }.toSet()
    return meals
        .filter { meal -> meal.date?.let { !it.isBefore(today) && !it.isAfter(last) } != false }
        .flatMap { it.data.list("ingredients") }
        .map(::named)
        .filter { it.isNotEmpty() && it !in had }
        .distinct()
        .map { it.replaceFirstChar(Char::titlecase) }
}

/** One line of a day: an event of a calendar, or a thing that has a date. */
class Line(
    val kind: String,
    val title: String,
    val place: String,
    val day: LocalDate,
    /** Nothing for the whole day. */
    val time: LocalTime?,
)

private const val EVENT = "event"
private val IN_THE_DAY = setOf("appointment", "reminder", "bill", "parcel")

/** What has a date from `today` on, the soonest first. Tasks are listed apart. */
fun Agenda.lines(
    today: LocalDate,
    zone: ZoneId,
): List<Line> {
    fun time(at: Long) = Instant.ofEpochMilli(at).atZone(zone)
    val of =
        events.map { event ->
            val start = event.day?.let(LocalDate::parse)
            val day = start ?: time(event.startAt).toLocalDate()
            // One that goes on for days is of today once it has begun.
            val shown = if (day.isBefore(today)) today else day
            Line(EVENT, event.title, event.place.orEmpty(), shown, if (start == null) time(event.startAt).toLocalTime() else null)
        } +
            items.filter { it.kind in IN_THE_DAY && it.doneAt == null }.mapNotNull { item ->
                val day = item.date ?: return@mapNotNull null
                Line(item.kind, item.title, item.field("where"), day, item.dueAt?.let { time(it).toLocalTime() })
            }
    return of.filter { !it.day.isBefore(today) }.sortedWith(compareBy<Line> { it.day }.thenBy { it.time ?: LocalTime.MIN })
}

/** What comes next: not what already started today. */
fun Agenda.next(
    today: LocalDate,
    now: LocalTime,
    zone: ZoneId,
): Line? = lines(today, zone).firstOrNull { line -> line.day != today || line.time?.isBefore(now) != true }

/** The last characters of the number of a document, which is all a list is told of it. */
fun endingOf(item: Item): String? = (item.data["number"] as? JsonObject)?.words("ends")?.ifEmpty { null }
