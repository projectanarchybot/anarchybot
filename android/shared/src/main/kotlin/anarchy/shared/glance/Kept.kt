// What a widget keeps on the device: the choices of each, the things read for them and what was
// pressed and has not got there yet.
package anarchy.shared.glance

import anarchy.shared.contract.Agenda
import anarchy.shared.contract.Item
import anarchy.shared.contract.Piece
import anarchy.shared.contract.Routine
import anarchy.shared.contract.WeekNumber
import kotlinx.serialization.Serializable

/** What was chosen for one widget, on the server and by the person it was chosen for. */
@Serializable
data class Choice(
    val server: String,
    val person: String,
    val bot: String? = null,
    val text: Boolean = true,
    val money: Boolean = false,
)

@Serializable
data class Fetched(
    val server: String = "",
    val person: String = "",
    val items: Map<String, List<Item>> = emptyMap(),
    val agenda: Agenda = Agenda(),
    val at: Long = 0,
    val spent: Spent? = null,
    /** The numbers of the week, empty when none was chosen; nothing while they were not read. */
    val week: List<WeekNumber>? = null,
    val routines: List<Routine>? = null,
    /** The summaries the server can speak. */
    val heard: List<Piece> = emptyList(),
)

/** What a month spent, and the most it may, in cents. */
@Serializable
data class Spent(
    val currency: String = "",
    val total: Long = 0,
    val ceiling: Long? = null,
    /** `YYYY-MM`. */
    val month: String = "",
)

/** What a button does. `done` and `undone` of a thing, a line `add`ed, `later`, or a yes to a request. */
@Serializable
enum class Deed { Done, Undone, Add, Later, Yes }

@Serializable
data class Act(
    val deed: Deed,
    /** The thing, or the request. For lines added, the lines, so that others are another act. */
    val target: String,
    val kind: String = "",
    /** The version the thing was at when it was pressed. */
    val version: Int = 0,
    /** Which dose of a medicine, `HH:MM`. */
    val at: String? = null,
    val title: String = "",
    val list: String = "",
) {
    /** Pressed twice, it is the same one. */
    val key: String get() = "${deed.name}:$target:${at.orEmpty()}"

    /** Marked and unmarked of the same thing take each other back. */
    fun takesBack(other: Act) = target == other.target && at == other.at && setOf(deed, other.deed) == setOf(Deed.Done, Deed.Undone)
}

/** An act waiting for the server: whose it is, and when it was pressed. */
@Serializable
data class Pending(
    val server: String,
    val person: String,
    val act: Act,
    val made: Long,
)

/**
 * What waits, with what was just pressed. Pressed twice, it is there once. Taken back, the earlier press leaves, so
 * that the same can be pressed again and the last one is what gets there.
 */
fun List<Pending>.pressed(one: Pending): List<Pending> {
    fun Pending.sameOwner() = server == one.server && person == one.person
    val standing = filterNot { it.sameOwner() && it.act.takesBack(one.act) }
    return if (standing.any { it.sameOwner() && it.act.key == one.act.key }) standing else standing + one
}
