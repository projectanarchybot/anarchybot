// Days as the things keep them, `YYYY-MM-DD`, and as a person reads them (web/src/things/dates.ts).
package anarchy.shared.things

import anarchy.shared.generated.PageWords
import anarchy.shared.generated.Words
import anarchy.shared.glance.locale
import anarchy.shared.glance.longDay
import java.time.LocalDate
import java.time.format.TextStyle
import java.time.temporal.ChronoUnit

private const val WEEK = 7L

fun daysUntil(
    day: LocalDate,
    today: LocalDate,
): Long = ChronoUnit.DAYS.between(today, day)

private fun Words.weekdayName(day: LocalDate): String =
    day.dayOfWeek
        .getDisplayName(TextStyle.FULL, locale)
        .replace("-feira", "")
        .replaceFirstChar { it.titlecase(locale) }

/** "Hoje", "Sexta, 25" within the week to come, "Domingo" within the one gone, "5 de janeiro" further. */
fun dayLabel(
    words: Words,
    pages: PageWords,
    day: LocalDate,
    today: LocalDate,
): String {
    val days = daysUntil(day, today)
    return when {
        days == 0L -> pages.things_today
        days == 1L -> pages.things_tomorrow
        days == -1L -> pages.things_yesterday
        days in 2 until WEEK -> "${words.weekdayName(day)}, ${day.dayOfMonth}"
        days < 0 && days > -WEEK -> words.weekdayName(day)
        else -> words.longDay(day)
    }
}

/** A day as a thing keeps it, when it is one. */
fun dateOrNull(day: String?): LocalDate? = day?.let { runCatching { LocalDate.parse(it) }.getOrNull() }

/** "07:30" as a clock is read, "7:30". */
fun clockTime(time: String): String = time.removePrefix("0")
