// The line of the day: which routines have an hour today and where each one is drawn on it
// (web/src/routines/day.ts).
package anarchy.shared.things

import anarchy.shared.contract.Routine
import anarchy.shared.contract.When
import java.time.Instant
import java.time.LocalDate
import java.time.ZoneId
import kotlin.math.ceil

/** Where the line begins, unless something comes earlier, and where it ends. */
private const val BEGINS = 6 * 60
private const val ENDS = 24 * 60
private const val HOUR = 60
private const val MARGIN = 20f

/** The room of one name and its bot, and the narrowest the line is drawn. */
private const val SLOT = 150f
private const val NARROWEST = 640f

data class Moment(
    val id: String,
    val name: String,
    val agentId: String,
    val minutes: Int,
    val state: String,
)

data class Placed(
    val moment: Moment,
    val x: Float,
    val above: Boolean,
)

class DayOfRoutines(
    val placed: List<Placed>,
    val width: Float,
    /** Where a time of day falls, from the left. */
    val x: (Int) -> Float,
)

private fun dayOf(at: Long): LocalDate = Instant.ofEpochMilli(at).atZone(ZoneId.systemDefault()).toLocalDate()

private fun runsOn(
    at: When,
    date: LocalDate,
): Boolean {
    if (at.kind != "clock") return false
    val monthDay = at.monthDay ?: return date.dayOfWeek.value in at.days
    // Past the end of the month means its last day.
    return date.dayOfMonth == minOf(monthDay, date.lengthOfMonth())
}

/** What the eyes of the bot of a routine say of its last run. */
fun routineState(
    routine: Routine,
    now: Long,
): String {
    val latest = routine.runs.firstOrNull() ?: return "resting"
    if (latest.status == "running" || latest.status == "queued") return "working"
    return if (latest.status == "done" && dayOf(latest.at) == dayOf(now)) "done" else "resting"
}

/** Those that are on and have an hour today, the earliest first. */
fun todayOf(
    routines: List<Routine>,
    now: Long,
): List<Moment> {
    val date = dayOf(now)
    return routines
        .filter { it.on && runsOn(it.`when`, date) }
        .map { routine ->
            val written =
                routine.`when`
                    .at
                    .split(':')
                    .map { it.toIntOrNull() ?: 0 }
            val hours = written.getOrElse(0) { 0 }
            val minutes = written.getOrElse(1) { 0 }
            Moment(routine.id, routine.name, routine.agentId, hours * HOUR + minutes, routineState(routine, now))
        }.sortedBy { it.minutes }
}

/**
 * Sides are taken in turn going away from now, above first, so that neighbours do not meet; two
 * that still would on one side are pushed apart, and the line grows to hold them.
 */
fun arrange(
    moments: List<Moment>,
    now: Int,
    room: Float,
): DayOfRoutines {
    val begins = minOf(BEGINS, moments.minOfOrNull { it.minutes / HOUR * HOUR } ?: BEGINS)
    val width = maxOf(room, NARROWEST, ceil(moments.size / 2f) * SLOT)
    val x = { minutes: Int -> MARGIN + (maxOf(minutes, begins) - begins) / (ENDS - begins).toFloat() * (width - MARGIN) }
    val past = moments.count { it.minutes <= now }
    val placed =
        moments
            .mapIndexed { at, one ->
                val away = if (at < past) past - 1 - at else at - past
                Placed(one, x(one.minutes), away % 2 == 0)
            }.toMutableList()
    for (above in listOf(true, false)) {
        val row = placed.indices.filter { placed[it].above == above }
        var from = SLOT / 2
        for (at in row) {
            placed[at] = placed[at].copy(x = maxOf(placed[at].x, from))
            from = placed[at].x + SLOT
        }
        var to = width - SLOT / 2
        for (at in row.reversed()) {
            placed[at] = placed[at].copy(x = minOf(placed[at].x, to))
            to = placed[at].x - SLOT
        }
    }
    return DayOfRoutines(placed, width, x)
}
