// When a routine runs and how it stands, in words (web/src/routines/words.ts and watch.ts).
package anarchy.app.screens

import anarchy.app.ui.capitalized
import anarchy.app.ui.shortDay
import anarchy.app.ui.timeOf
import anarchy.shared.contract.Routine
import anarchy.shared.contract.When
import anarchy.shared.generated.PageWords
import anarchy.shared.generated.Words
import anarchy.shared.glance.locale
import anarchy.shared.glance.money
import anarchy.shared.look.LocalWords
import anarchy.shared.look.pageWords
import anarchy.shared.things.Money
import anarchy.shared.things.dayOfMonthSaid
import android.icu.text.ListFormatter
import androidx.compose.runtime.Composable
import java.time.DayOfWeek
import java.time.Instant
import java.time.LocalDate
import java.time.ZoneId
import java.time.format.TextStyle
import java.time.temporal.ChronoUnit

private const val HOUR = 60
private const val MINUTE_MS = 60_000L
private const val WEEK = 7
private const val LAST_DAY = 31
private const val SOON_HOURS = 3
private val WORKDAYS = listOf(1, 2, 3, 4, 5)

private fun dayAt(at: Long): LocalDate = Instant.ofEpochMilli(at).atZone(ZoneId.systemDefault()).toLocalDate()

/** 1 is Monday. */
internal fun Words.dayName(
    day: Int,
    style: TextStyle = TextStyle.FULL,
): String =
    DayOfWeek
        .of(day)
        .getDisplayName(style, locale)
        .replace("-feira", "")
        .removeSuffix(".")

fun Words.dayLetter(day: Int): String = dayName(day, TextStyle.NARROW)

private fun Words.listed(items: List<String>): String = ListFormatter.getInstance(locale).format(items)

/** A time of day as typed, `HH:MM`, without the zero before the hour. */
private fun clock(at: String) = at.removePrefix("0")

fun PageWords.interval(minutes: Int): String =
    if (minutes % HOUR == 0) routinesPage_everyHours(minutes / HOUR) else routinesPage_everyMinutes(minutes)

fun describeWhen(
    w: Words,
    pages: PageWords,
    at: When,
): String {
    if (at.kind == "call") return pages.routinesPage_onCall
    if (at.kind == "every") {
        val (from, to) = at.from to at.to
        if (from == null || to == null) return pages.interval(at.minutes)
        val hours = pages.routinesPage_between(pages.interval(at.minutes), clock(from), clock(to))
        if (at.days.isEmpty()) return hours
        return "$hours, ${w.listed(at.days.map { w.dayName(it, TextStyle.SHORT) })}"
    }
    val time = clock(at.at)
    val only = at.days.singleOrNull()
    return when {
        at.monthDay != null -> pages.routinesPage_monthly(at.monthDay.toString(), time)
        at.days.size == WEEK -> pages.routinesPage_everyDay(time)
        at.days == WORKDAYS -> pages.routinesPage_weekdays(time)
        only != null -> pages.routinesPage_oneDay(w.dayName(only), only > WORKDAYS.size, time)
        else -> pages.routinesPage_someDays(w.capitalized(w.listed(at.days.map { w.dayName(it, TextStyle.SHORT) })), time)
    }
}

/** When it runs, as short as the tag of a card: "Dias úteis, 8:40". */
fun briefWhen(
    w: Words,
    pages: PageWords,
    at: When,
): String {
    if (at.kind != "clock") return describeWhen(w, pages, at)
    val style = if (at.days.size > 2) TextStyle.SHORT else TextStyle.FULL
    val on =
        when {
            at.monthDay == LAST_DAY -> pages.routinesPage_lastDay
            at.monthDay != null -> pages.routinesPage_dayOfMonth(at.monthDay.toString())
            at.days.size == WEEK -> pages.routinesPage_daily
            at.days == WORKDAYS -> pages.routinesPage_workdays
            else -> w.capitalized(w.listed(at.days.map { w.dayName(it, style) }))
        }
    return "$on, ${clock(at.at)}"
}

/** "Hoje, 07:00", "Amanhã, 07:00", "Segunda, 09:00", "3 de jan., 09:00". */
@Composable
fun momentSaid(at: Long): String {
    val w = LocalWords.current
    val pages = pageWords()
    val day = dayAt(at)
    val ahead = ChronoUnit.DAYS.between(LocalDate.now(), day)
    val said =
        when {
            ahead == 1L -> pages.things_tomorrow
            ahead == 0L -> pages.things_today
            ahead == -1L -> pages.things_yesterday
            ahead in -(WEEK - 1L)..WEEK - 1L -> w.dayName(day.dayOfWeek.value)
            else -> w.shortDay(day)
        }
    return "${w.capitalized(said)}, ${timeOf(at)}"
}

/** What a card says of a routine: how it stands now, what the last run gave, or when the next one is. */
@Composable
fun standing(routine: Routine): Pair<String, String> {
    val w = LocalWords.current
    val pages = pageWords()
    val status = routine.runs.firstOrNull()?.status
    val said =
        mapOf(
            "queued" to pages.routinesPage_status_queued,
            "running" to pages.routinesPage_status_running,
            "waiting" to pages.routinesPage_status_waiting,
            "paused" to pages.routinesPage_status_paused,
            "failed" to pages.routinesPage_status_failed,
            "limit" to pages.routinesPage_status_limit,
            "stopped" to pages.routinesPage_status_stopped,
        )
    val off =
        mapOf(
            "agent" to pages.routinesPage_offReasons_agent,
            "folder" to pages.routinesPage_offReasons_folder,
            "flow" to pages.routinesPage_offReasons_flow,
            "retired" to pages.routinesPage_offReasons_retired,
            "access" to pages.routinesPage_offReasons_access,
        )
    routine.off?.let { return (off[it] ?: it) to "muted" }
    if (status == "queued" || status == "running") return said.getValue(status) to "green"
    if (status == "waiting" || status == "paused") return said.getValue(status) to "orange"
    if (!routine.on) return pages.routinesPage_paused to "muted"
    if (status == "failed" || status == "limit") return said.getValue(status) to "red"
    if (status == "stopped") return said.getValue(status) to "muted"
    val latest = routine.runs.firstOrNull()
    if (latest != null && dayAt(latest.at) == LocalDate.now()) {
        return (if (latest.quiet) pages.routinesPage_quietToday else pages.routinesPage_doneToday) to "muted"
    }
    val next = routine.next ?: return pages.routinesPage_waiting to "muted"
    if (dayAt(next) != LocalDate.now()) return momentSaid(next) to "muted"
    val minutes = ((next - System.currentTimeMillis() + MINUTE_MS - 1) / MINUTE_MS).toInt()
    return when {
        minutes >= SOON_HOURS * HOUR -> w.capitalized(pages.things_today)
        minutes < HOUR -> pages.routinesPage_inMinutes(minutes.coerceAtLeast(1))
        else -> pages.routinesPage_inHours(minutes / HOUR)
    } to "muted"
}

/** How a watch stands, in the line under its name. */
fun watchNote(
    w: Words,
    pages: PageWords,
    routine: Routine,
): String {
    val watch = routine.watch ?: return ""
    val looked = routine.state?.looked
    val trouble =
        when (routine.state?.trouble) {
            "refused" -> pages.watches_troubles_refused
            "gone" -> pages.watches_troubles_gone
            "unanswered" -> pages.watches_troubles_unanswered
            "missing" -> pages.watches_troubles_missing
            else -> null
        }
    if (watch.kind == "news") return watch.detail ?: briefWhen(w, pages, routine.`when`)
    if (watch.kind == "page") {
        val changedToday = routine.state?.changed?.let { dayAt(it) == LocalDate.now() } == true
        val now = if (changedToday) pages.watches_changedToday else pages.watches_unchanged
        return "${watch.detail ?: pages.watches_page}. ${trouble ?: if (looked != null) now else pages.watches_notYet}"
    }
    val price = routine.state?.price?.let { w.money(Money(it.cents, it.currency)) }
    val seen =
        if (price == null || looked == null) {
            null
        } else if (dayAt(looked) == LocalDate.now()) {
            pages.watches_today(price)
        } else {
            pages.watches_on(price, w.dayOfMonthSaid(dayAt(looked)))
        }
    val limit = watch.below?.let { pages.watches_below(w.money(Money(it.cents, it.currency))) }
    return listOfNotNull(trouble ?: seen ?: pages.watches_notYet, limit).joinToString(". ")
}
