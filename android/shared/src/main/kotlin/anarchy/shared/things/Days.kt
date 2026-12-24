// Days as the things keep them, `YYYY-MM-DD`, and as a person reads them (web/src/things/dates.ts).
package anarchy.shared.things

import anarchy.shared.generated.PageWords
import anarchy.shared.generated.Words
import anarchy.shared.glance.locale
import java.text.NumberFormat
import java.time.Instant
import java.time.LocalDate
import java.time.ZoneId
import java.time.format.TextStyle
import java.time.temporal.ChronoUnit

private const val WEEK = 7L
private const val KILO = 1_000L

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
        else -> words.dayOfMonthSaid(day)
    }
}

/** A day as a thing keeps it, when it is one. */
fun dateOrNull(day: String?): LocalDate? = day?.let { runCatching { LocalDate.parse(it) }.getOrNull() }

/** "07:30" as a clock is read, "7:30". */
fun clockTime(time: String): String = time.removePrefix("0")

/** "5 de janeiro", as the web writes a day far from today. */
fun Words.dayOfMonthSaid(day: LocalDate): String {
    val month = day.month.getDisplayName(TextStyle.FULL, locale)
    return if (language.startsWith("pt")) "${day.dayOfMonth} de $month" else "$month ${day.dayOfMonth}"
}

/** The month of a moment, "março", with the year when it is another one. */
fun Words.monthSaid(
    at: Long,
    today: LocalDate,
): String {
    val day = Instant.ofEpochMilli(at).atZone(ZoneId.systemDefault()).toLocalDate()
    val month = day.month.getDisplayName(TextStyle.FULL, locale)
    if (day.year == today.year) return month
    return if (language.startsWith("pt")) "$month de ${day.year}" else "$month ${day.year}"
}

/** "820 KB", "1,4 MB". */
fun Words.fileSize(bytes: Long): String {
    val number = NumberFormat.getInstance(locale)
    number.maximumFractionDigits = 0
    if (bytes < KILO) return "$bytes B"
    if (bytes < KILO * KILO) return "${number.format(bytes.toDouble() / KILO)} KB"
    number.maximumFractionDigits = 1
    if (bytes < KILO * KILO * KILO) return "${number.format(bytes.toDouble() / (KILO * KILO))} MB"
    return "${number.format(bytes.toDouble() / (KILO * KILO * KILO))} GB"
}
