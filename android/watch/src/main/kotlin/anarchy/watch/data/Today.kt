// What of the things of the day matters now, in the order it is shown.
package anarchy.watch.data

import anarchy.shared.contract.CalendarEvent
import anarchy.shared.contract.Item
import java.time.Instant
import java.time.LocalDate
import java.time.LocalTime
import java.time.ZoneId
import java.time.format.DateTimeFormatter
import java.time.format.FormatStyle
import java.util.Locale

/** A bill or a care of the house is shown from this many days before. */
private const val SOON_DAYS = 3L

private const val APPOINTMENT = "appointment"

fun time(at: Long): String =
    DateTimeFormatter.ofLocalizedTime(FormatStyle.SHORT).format(Instant.ofEpochMilli(at).atZone(ZoneId.systemDefault()))

/** `YYYY-MM-DD` as the person reads it, without the year. */
fun dayName(day: String): String =
    runCatching { LocalDate.parse(day).format(DateTimeFormatter.ofPattern("d MMM", Locale.getDefault())) }.getOrDefault(day)

/** One thing on the way today: of the things kept or of a calendar. */
data class Coming(
    val title: String,
    val place: String?,
    val at: Long?,
    val item: Item?,
)

/** The appointments and the events of today, the ones with an hour first. */
fun appointments(
    items: List<Item>,
    events: List<CalendarEvent>,
    day: String = today(),
): List<Coming> =
    (
        items.filter { it.kind == APPOINTMENT && it.day == day }.map { Coming(it.title, it.field("where"), it.dueAt, it) } +
            events
                .filter { it.day == null || reached(it.day, day) }
                .map { Coming(it.title, it.place, it.startAt.takeIf { _ -> it.day == null }, null) }
    ).sortedBy { it.at ?: Long.MAX_VALUE }

/** Whether there is a day of it and it is no later than `day`. */
private fun reached(
    of: String?,
    day: String,
): Boolean = of != null && of <= day

/** Whether it is due, or nearly, so that it is worth a line of today. */
private fun Item.soon(day: String): Boolean = reached(this.day, LocalDate.parse(day).plusDays(SOON_DAYS).toString())

/** The times of a medicine still to be taken today, `HH:MM`. */
fun Item.doses(day: String = today()): List<String> {
    if (kind != "medicine") return emptyList()
    if ((field("until") ?: day) < day) return emptyList()
    val taken = words("marks")
    return words("times").filterNot { "$day $it" in taken }.sorted()
}

/** Whether the habit was already done today. */
fun Item.marked(day: String = today()): Boolean = day in words("marks")

/** The days of this week on which the habit was done. */
fun Item.thisWeek(day: LocalDate = LocalDate.now()): Int {
    val monday = day.minusDays(day.dayOfWeek.value - 1L).toString()
    return words("marks").count { it >= monday }
}

/** The things of today other than appointments and tasks, the pressing ones first. */
fun pressing(
    items: List<Item>,
    day: String = today(),
    now: LocalTime = LocalTime.now(),
): List<Item> =
    items
        .filter {
            when (it.kind) {
                "bill", "upkeep", "subscription", "document" -> it.soon(day)
                "medicine" -> it.doses(day).firstOrNull()?.let { dose -> dose <= now.plusHours(1).toString() } == true
                "parcel", "habit" -> true
                "meal", "contact", "reminder" -> reached(it.day, day)
                else -> false
            }
        }.sortedBy {
            when (it.kind) {
                "medicine" -> 0
                "habit" -> 2
                else -> 1
            }
        }

/** Tasks of today and those left from before. */
fun tasks(
    items: List<Item>,
    day: String = today(),
): List<Item> = items.filter { it.kind == "task" && (it.day == null || reached(it.day, day)) && it.stage != "doing" }

fun shopping(items: List<Item>): List<Item> = items.filter { it.kind == "entry" }
