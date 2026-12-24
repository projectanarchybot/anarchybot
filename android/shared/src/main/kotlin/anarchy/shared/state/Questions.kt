// What the pages ask of the server, each under the name its answer is kept by.
package anarchy.shared.state

import anarchy.shared.contract.Command
import anarchy.shared.contract.Commands

/** `field` is where the answer comes in the reply. A paged one is asked page by page until it ends. */
class Question(
    val name: String,
    val field: String,
    val paged: Boolean = false,
    val command: (Int) -> Command,
) {
    constructor(name: String, field: String, command: Command) : this(name, field, false, { command })
}

object Questions {
    /** The cards of one column. Those of done only since `since`. */
    fun cards(
        stage: String,
        since: Long? = null,
    ) = Question("cards:$stage", "items", paged = true) { Commands.items(it, stage = stage, doneSince = since) }

    /** What is left to do on `day`. */
    fun today(day: String) = Question("today", "items", paged = true) { Commands.items(it, from = day, to = day, done = false) }

    /** What still has a reminder to give. */
    fun ahead(day: String) = Question("ahead", "items", paged = true) { Commands.items(it, from = day, done = false) }

    fun days(
        from: String,
        to: String,
    ) = Question("agenda:$from", "agenda", Commands.agenda(from, to))

    val calendars = Question("calendars", "calendars", Commands.calendars())

    val line = Question("boardLine", "boardLine", Commands.boardLine())

    val voice = Question("voice", "voice", Commands.voice())
}
