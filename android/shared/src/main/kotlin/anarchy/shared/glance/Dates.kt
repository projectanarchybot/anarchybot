// Dates, hours and money as the person reads them.
package anarchy.shared.glance

import anarchy.shared.generated.Words
import anarchy.shared.things.Money
import java.math.BigDecimal
import java.text.NumberFormat
import java.time.Instant
import java.time.LocalDate
import java.time.LocalTime
import java.time.ZoneId
import java.time.format.DateTimeFormatter
import java.time.temporal.ChronoUnit
import java.util.Currency
import java.util.Locale

private const val WEEK = 7L
private const val CENTS = 2

val Words.locale: Locale get() = Locale.forLanguageTag(language)

/** `7:30`, as a clock is read. */
fun clockOf(time: LocalTime): String = "%d:%02d".format(Locale.ROOT, time.hour, time.minute)

fun clockOf(
    at: Long,
    zone: ZoneId,
): String = clockOf(Instant.ofEpochMilli(at).atZone(zone).toLocalTime())

private fun Words.written(
    day: LocalDate,
    portuguese: String,
    english: String,
): String =
    DateTimeFormatter
        .ofPattern(if (language.startsWith("pt")) portuguese else english, locale)
        .format(day)
        .replace("-feira", "")

/** `Quarta, 23 de dezembro`. */
fun Words.longDay(day: LocalDate): String =
    written(day, "EEEE, d 'de' MMMM", "EEEE, d MMMM").replaceFirstChar { it.titlecase(locale) }

/** A day near enough goes by its name. */
fun Words.shortDay(
    day: LocalDate,
    today: LocalDate,
): String =
    if (ChronoUnit.DAYS.between(today, day) in 0 until WEEK) {
        written(day, "EEEE", "EEEE").lowercase(locale)
    } else {
        written(day, "d 'de' MMM", "d MMM")
    }

/** Without its cents when there are none, as `R$ 1.240`. */
fun Words.money(money: Money): String {
    val currency = runCatching { Currency.getInstance(money.currency) }.getOrNull() ?: return ""
    val format = NumberFormat.getCurrencyInstance(locale)
    format.currency = currency
    return format.format(BigDecimal.valueOf(money.cents, CENTS)).replace(' ', ' ')
}
