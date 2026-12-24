// What is known when a widget is drawn: the team, what was read for it and what was pressed and
// has not got there yet.
package anarchy.shared.glance

import anarchy.shared.contract.Item
import anarchy.shared.contract.WeekNumber
import anarchy.shared.generated.Words
import anarchy.shared.state.TeamState
import anarchy.shared.state.stateOf
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import java.time.DayOfWeek
import java.time.Instant
import java.time.LocalDate
import java.time.LocalTime
import java.time.YearMonth
import java.time.ZoneId
import java.time.temporal.TemporalAdjusters

/** After this long without news, what is shown says since when. */
const val OLD_AFTER_MS = 2 * 60 * 60 * 1000L

class Input(
    val words: Words,
    /** Nothing while the device is not in a server. */
    val team: TeamState?,
    val choice: Choice?,
    val server: String,
    val fetched: Fetched,
    val pending: List<Pending>,
    val now: Long,
    val zone: ZoneId,
) {
    val today: LocalDate = Instant.ofEpochMilli(now).atZone(zone).toLocalDate()
    val time: LocalTime = Instant.ofEpochMilli(now).atZone(zone).toLocalTime()

    /** The choice, when it was made in this server by this person. */
    val chosen: Choice? = choice?.takeIf { team != null && it.server == server && it.person == team.me }

    private val read: Fetched =
        fetched.takeIf { team != null && it.server == server && it.person == team.me } ?: Fetched()

    private val acts = pending.filter { it.server == server && it.person == team?.me }.map { it.act }

    val agenda = read.agenda

    /** Who one talks to when no bot was chosen for the widget. */
    val mainBot: String? = team?.assistantId ?: team?.bots?.firstOrNull()?.id

    /** Of this month only: the total of another is not of now. */
    val spent: Spent? = read.spent?.takeIf { it.month == YearMonth.from(today).toString() }

    /** Of this week only. */
    val week: List<WeekNumber>? = read.week?.takeIf { mondayOf(dayOf(read.at)) == mondayOf(today) }

    val routines = read.routines

    val heard = read.heard

    fun dayOf(at: Long): LocalDate = Instant.ofEpochMilli(at).atZone(zone).toLocalDate()

    val since: String? = read.at.takeIf { it > 0 && now - it > OLD_AFTER_MS }?.let { words.app_oldSince(clockOf(it, zone)) }

    fun asked(approvalId: String) = acts.any { it.deed == Deed.Yes && it.target == approvalId }

    /** The lines pressed to be put on a list, as things of it until the server has them. */
    fun added(list: String): List<Item> =
        acts
            .filter { it.deed == Deed.Add && it.list == list }
            .flatMap { act -> act.title.lines().map { Item(id = "${act.key}:$it", kind = act.kind, list = list, title = it) } }

    fun put(off: Item) = acts.any { it.deed == Deed.Later && it.target == off.id }

    /** The things of a kind, as they will be once what was pressed gets there. */
    fun things(kind: String): List<Item> = read.items[kind].orEmpty().map { after(it) }

    private fun after(item: Item): Item =
        acts.filter { it.target == item.id }.fold(item) { held, act ->
            val marked = held.kind == "habit" || held.kind == "medicine"
            when {
                act.deed == Deed.Done && marked -> held.marked(if (act.at == null) "$today" else "$today ${act.at}")
                act.deed == Deed.Done -> held.copy(doneAt = now)
                act.deed == Deed.Undone -> held.copy(doneAt = null)
                else -> held
            }
        }

    fun bot(id: String): Face {
        val team = requireNotNull(team)
        val agent = team.agent(id)
        return Face(agent.shape, agent.color, team.stateOf(id, now))
    }
}

fun mondayOf(day: LocalDate): LocalDate = day.with(TemporalAdjusters.previousOrSame(DayOfWeek.MONDAY))

private fun Item.marked(mark: String): Item {
    val marks = (data["marks"] as? JsonArray).orEmpty()
    return copy(data = JsonObject(data + ("marks" to JsonArray(marks + JsonPrimitive(mark)))))
}
