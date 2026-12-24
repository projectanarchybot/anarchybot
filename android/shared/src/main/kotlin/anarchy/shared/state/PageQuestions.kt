// What the pages opened from the apps ask of the server, each under the name its answer is kept by.
package anarchy.shared.state

import anarchy.shared.contract.Commands
import anarchy.shared.contract.PageCommands

object PageQuestions {
    val lists = Question("itemLists", "itemLists", PageCommands.itemLists())

    /** Every thing of a list of the person, or of a ready one by its kind. */
    fun things(
        kind: String,
        list: String? = null,
    ) = Question("things:$kind:${list.orEmpty()}", "items", paged = true) { Commands.items(it, kind = kind, list = list) }

    fun changes(
        kind: String,
        list: String,
    ) = Question("changes:$kind:$list", "itemChanges", PageCommands.itemChanges(kind, list))

    fun money(month: String) = Question("money:$month", "money", PageCommands.money(month))

    /** What of a kind still waits. */
    fun waiting(kind: String) = Question("open:$kind", "items", paged = true) { Commands.items(it, kind = kind, done = false) }

    /** The things whose words have `text`. */
    fun found(text: String) = Question("found", "items", paged = true) { Commands.items(it, text = text) }

    fun facts(archived: Boolean) = Question("facts:$archived", "facts", paged = true) { PageCommands.facts(it, archived) }

    val memory = Question("memory", "memory", PageCommands.memory())
    val findings = Question("findings", "findings", PageCommands.memoryFindings())
    val documentFiles = Question("documentFiles", "documentFiles", PageCommands.documentFiles())

    /** The latest pages of the diary. */
    fun diary(from: String) = Question("diary", "items", paged = true) { Commands.items(it, kind = "diary", from = from) }
}
