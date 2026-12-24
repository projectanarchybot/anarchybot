// The widgets of the numbers of the person and of what the morning brought.
package anarchy.shared.glance

import anarchy.shared.contract.Routine
import anarchy.shared.contract.Run
import anarchy.shared.contract.WeekNumber
import anarchy.shared.generated.Icons
import anarchy.shared.things.homeCurrency
import java.time.DayOfWeek
import java.time.Instant
import anarchy.shared.things.Money as Sum

private const val NOON = "12:00"

/** In the order the numbers were chosen, as the approved drawing colours them. */
private val WEEK_COLORS = listOf("green", "violet", "orange")

private const val ROUTINES = "#/rotinas"

private fun part(
    done: Long,
    of: Long,
): Float = if (of <= 0) 0f else (done.toFloat() / of).coerceIn(0f, 1f)

internal fun money(
    input: Input,
    choice: Choice,
): Scene {
    val w = input.words
    val spent = input.spent
    val shown = spent.takeIf { choice.money }

    fun said(cents: Long) = w.money(Sum(cents, shown?.currency?.ifEmpty { null } ?: homeCurrency(w.language)))
    val total = shown?.total ?: 0
    val ceiling = shown?.ceiling?.takeIf { it > 0 }
    val over = ceiling != null && total > ceiling
    val note =
        when {
            ceiling == null -> ""
            over -> w.app_overCeiling(said(ceiling))
            else -> w.app_ofCeiling(said(ceiling))
        }
    return Scene.Money(
        w.app_widgetName_money,
        shown?.let { said(it.total) } ?: "—",
        note,
        over,
        ceiling?.let { part(total, it) },
        Tap.Open(HOME),
        input.since,
    )
}

internal fun week(
    input: Input,
    choice: Choice,
): Scene {
    val w = input.words
    val numbers =
        input.week
            ?: return Scene.Note(w.app_widgetName_week, w.app_widgetAbout_week, Tap.Open(HOME), Icons.heartPulse, "red")
    // Chosen by saying it to the main bot, as "Mudar" of the web does.
    val choose = input.mainBot?.let { talkTo(it, "semana") } ?: Tap.Open(NEW_BOT)
    if (numbers.isEmpty()) {
        return Scene.Note(w.app_widgetName_week, w.app_weekChoose, choose, Icons.heartPulse, "red")
    }

    fun said(
        value: Long,
        number: WeekNumber,
    ): String {
        val currency = number.currency ?: return value.toString()
        return if (choice.money) w.money(Sum(value, currency)) else "—"
    }
    val left = DayOfWeek.SUNDAY.value - input.today.dayOfWeek.value
    return Scene.Week(
        w.app_widgetName_week,
        w.app_daysLeft(left),
        numbers.zip(WEEK_COLORS).map { (number, color) ->
            val done = number.done
            val hidden = number.currency != null && !choice.money
            val value =
                when {
                    done == null -> w.offering_uncounted
                    hidden -> "—"
                    else -> w.offering_of(said(done, number), said(number.of, number))
                }
            Measure(number.label, value, if (done == null || hidden) 0f else part(done, number.of), color)
        },
        Tap.Open(HOME),
        input.since,
    )
}

/** By the clock, before noon, and not one that only watches. */
private val Routine.ofTheMorning: Boolean
    get() = on && watch == null && `when`.kind == "clock" && `when`.monthDay == null && `when`.at < NOON

/** What it wrote today, when it did. */
private fun Routine.wrote(input: Input): Run? =
    runs.firstOrNull { it.status == "done" && !it.quiet && input.dayOf(it.at) == input.today }

internal fun morning(input: Input): Scene {
    val w = input.words
    val team = requireNotNull(input.team)

    fun note(
        title: String,
        line: String,
        place: String = HOME,
    ) = Scene.Note(title, line, Tap.Open(place), Icons.zap, "orange")
    val routines = input.routines ?: return note(w.app_widgetName_morning, w.app_widgetAbout_morning)
    // One whose bot is gone brings nothing any more.
    val morning = routines.filter { routine -> routine.ofTheMorning && team.bots.any { it.id == routine.agentId } }
    if (morning.isEmpty()) return note(w.app_noMorning, w.app_noMorningNote, ROUTINES)
    // The first of the day greets; what comes later in the morning is about something else.
    val (routine, run) =
        morning.sortedBy { it.`when`.at }.firstNotNullOfOrNull { one -> one.wrote(input)?.let { one to it } }
            ?: return note(w.app_noSummaryToday, w.app_widgetAbout_morning)
    val bot = team.agent(routine.agentId)
    val latest =
        team.workspace
            ?.conversations
            ?.find { it.id == run.conversationId }
            ?.latest
            .orEmpty()
    // Only what the bot itself said: the person may have answered since.
    val said = "${bot.name}: "
    val line = if (latest.startsWith(said)) latest.removePrefix(said) else routine.name
    val piece = input.heard.find { it.title == routine.name && it.agentId == routine.agentId }
    val hear = piece?.let { Key(w.app_hear, Tap.Hear(it.id), strong = true, art = Icons.volume) }
    val see = Key(w.app_seeDay, Tap.Open(HOME), strong = hear == null)
    val hour =
        Instant
            .ofEpochMilli(run.at)
            .atZone(input.zone)
            .hour
    return Scene.Said(
        input.bot(bot.id),
        w.homePage_greeting(hour, team.myName),
        line,
        Tap.Open(HOME),
        listOfNotNull(hear, see),
        since = input.since,
    )
}
