// What the app says of times and of the steps of a bot, in the words of the web.
package anarchy.app.ui

import anarchy.shared.contract.Doing
import anarchy.shared.generated.Words
import anarchy.shared.look.LocalWords
import android.text.format.DateFormat
import android.text.format.DateUtils
import androidx.compose.runtime.Composable
import androidx.compose.ui.platform.LocalContext
import java.time.Instant
import java.time.LocalDate
import java.time.ZoneId
import java.time.format.DateTimeFormatter
import java.time.format.TextStyle
import java.time.temporal.ChronoUnit
import java.util.Date
import java.util.Locale
import kotlin.math.roundToInt

fun Words.step(
    kind: String,
    form: Int = 0,
): String = step[kind]?.getOrNull(form) ?: kind

fun Words.doing(step: Doing): String = "${step(step.kind)} ${step.target}".trim()

fun Words.request(kind: String): String = if (kind == "press") mayISend else requestNames[kind] ?: kind

/** How long a step took, as the web writes it. */
fun took(ms: Long): String {
    val total = (ms / 1000.0).roundToInt()
    return when {
        ms < 10_000 -> String.format(Locale.getDefault(), "%.1f s", ms / 1000.0)
        total < 60 -> "$total s"
        total % 60 == 0 -> "${total / 60} min"
        else -> "${total / 60} min ${total % 60} s"
    }
}

/** The time something took, by the minute and the hour: "40 s", "52 min", "3 h 12". */
fun workTime(ms: Long): String {
    val minutes = (ms / 60_000.0).roundToInt()
    val rest = minutes % 60
    return when {
        ms < 60_000 -> took(ms)
        minutes < 60 -> "$minutes min"
        rest == 0 -> "${minutes / 60} h"
        else -> String.format(Locale.ROOT, "%d h %02d", minutes / 60, rest)
    }
}

/** An hour of the day, as the system writes it. */
@Composable
fun timeOf(at: Long): String = DateFormat.getTimeFormat(LocalContext.current).format(Date(at))

/** The hour for today, "ontem" for the day before and the date for the rest. */
@Composable
fun whenOf(at: Long): String =
    when {
        at <= 0 -> ""
        DateUtils.isToday(at) -> timeOf(at)
        DateUtils.isToday(at + DateUtils.DAY_IN_MILLIS) -> LocalWords.current.yesterday
        else -> DateFormat.getDateFormat(LocalContext.current).format(Date(at))
    }

/** When something comes: at a time today, on a date and time otherwise. */
@Composable
fun comingAt(at: Long): String {
    val w = LocalWords.current
    val time = timeOf(at)
    if (DateUtils.isToday(at)) return w.atTime(time)
    return w.onDay("${DateFormat.getDateFormat(LocalContext.current).format(Date(at))}, $time")
}

internal fun Words.capitalized(text: String): String = text.replaceFirstChar { it.titlecase(Locale.forLanguageTag(language)) }

/** "Quinta": a day of the week by its name, in the language of the app. */
fun Words.weekday(day: LocalDate): String =
    capitalized(day.dayOfWeek.getDisplayName(TextStyle.FULL, Locale.forLanguageTag(language)).replace("-feira", ""))

/** A day and its month, as short as the language writes them. */
fun Words.shortDay(day: LocalDate): String {
    val locale = Locale.forLanguageTag(language)
    return DateTimeFormatter.ofPattern(DateFormat.getBestDateTimePattern(locale, "dMMM"), locale).format(day)
}

/** The day something of the past was, on its own: "Hoje", "Ontem" or a date. */
fun Words.pastDay(day: LocalDate): String =
    when (ChronoUnit.DAYS.between(day, LocalDate.now())) {
        0L -> capitalized(today)
        1L -> capitalized(yesterday)
        else -> shortDay(day)
    }

/** The day something is for, `YYYY-MM-DD`: "Hoje", "Quinta" or a date (dayFor of board/board.ts). */
fun Words.dayFor(day: String): String {
    val date = runCatching { LocalDate.parse(day) }.getOrNull() ?: return day
    return when (ChronoUnit.DAYS.between(LocalDate.now(), date)) {
        0L -> capitalized(today)
        1L -> capitalized(tomorrow)
        in 2L..6L -> weekday(date)
        else -> shortDay(date)
    }
}

/** When something was finished this week: the hour today, the day of the week before. */
@Composable
fun finishedAt(at: Long): String {
    if (DateUtils.isToday(at)) return whenOf(at)
    return LocalWords.current.weekday(Instant.ofEpochMilli(at).atZone(ZoneId.systemDefault()).toLocalDate())
}

/** A running time, "2:14" or "1:02:14". */
fun stopwatch(ms: Long): String {
    val total = (ms / 1000).coerceAtLeast(0)
    val hours = total / 3600
    val minutes = total / 60 % 60
    val seconds = total % 60
    return if (hours > 0) {
        String.format(Locale.ROOT, "%d:%02d:%02d", hours, minutes, seconds)
    } else {
        String.format(Locale.ROOT, "%d:%02d", minutes, seconds)
    }
}

/** When something of the past was: "Hoje, 14:33", "Ontem, 09:10", or the day when farther. */
@Composable
fun writtenAt(at: Long): String {
    val w = LocalWords.current
    val day =
        when {
            DateUtils.isToday(at) -> w.today
            DateUtils.isToday(at + DateUtils.DAY_IN_MILLIS) -> w.yesterday
            else -> return DateUtils.formatDateTime(LocalContext.current, at, DateUtils.FORMAT_SHOW_DATE or DateUtils.FORMAT_ABBREV_MONTH)
        }
    return "${day.replaceFirstChar(Char::uppercase)}, ${DateFormat.getTimeFormat(LocalContext.current).format(Date(at))}"
}
