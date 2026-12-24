// What the pages opened from the apps ask of the server, apart from what every screen asks
// (Commands.kt). The names are those of `Command` in crates/server/src/wire.rs, which a test holds
// this against.
package anarchy.shared.contract

import kotlinx.serialization.json.put

/** Every command of these pages. */
internal val PAGE_COMMANDS = listOf("startMenu", "itemLists", "itemChanges", "undoItem", "changeList", "money") +
    listOf("facts", "memory", "memoryFindings", "documentFiles", "removeMemoryNote", "confirmFact", "pinFact") +
    listOf("correctFact", "restoreFact", "answerProposal", "answerImports", "answerFinding", "importMemory", "revealItemField")

object PageCommands {
    /** The menu the person already had, kept by the server before it is moved. */
    fun startMenu(keys: List<String>) = plain("startMenu") { put("keys", texts(keys)) }

    /** How many of each kind, and of each list of the person, there are and still wait. */
    fun itemLists() = plain("itemLists")

    /** What changed lately in a list, or in one of the ready ones by its kind. */
    fun itemChanges(
        kind: String,
        list: String,
    ) = plain("itemChanges") {
        put("kind", kind)
        put("list", list)
    }

    /** What a month spent, in `YYYY-MM`. */
    fun money(month: String) = plain("money") { put("month", month) }

    fun undoItem(id: String) = plain("undoItem") { put("id", id) }

    /** Renames a list, shares it or not, or takes it away. */
    fun changeList(
        list: String,
        to: String? = null,
        everybody: Boolean? = null,
        remove: Boolean = false,
    ) = plain("changeList") {
        put("list", list)
        to?.let { put("to", it) }
        everybody?.let { put("everybody", it) }
        if (remove) put("remove", true)
    }

    /** A page of the sentences known of the person, or of the archive. */
    fun facts(
        page: Int,
        archived: Boolean,
    ) = plain("facts") {
        put("archived", archived)
        put("page", page)
    }

    fun memory() = plain("memory")

    fun memoryFindings() = plain("memoryFindings")

    fun documentFiles() = plain("documentFiles")

    fun removeMemoryNote(id: String) = plain("removeMemoryNote") { put("id", id) }

    fun confirmFact(id: String) = plain("confirmFact") { put("id", id) }

    fun restoreFact(id: String) = plain("restoreFact") { put("id", id) }

    fun pinFact(
        id: String,
        pinned: Boolean,
    ) = plain("pinFact") {
        put("id", id)
        put("pinned", pinned)
    }

    fun correctFact(
        id: String,
        text: String,
        subject: String,
    ) = plain("correctFact") {
        put("id", id)
        put("text", text)
        put("subject", subject)
    }

    fun answerProposal(
        id: String,
        keep: Boolean,
        everyone: Boolean = false,
    ) = plain("answerProposal") {
        put("id", id)
        put("keep", keep)
        put("everyone", everyone)
    }

    /** Keeps, or lets go, all that was brought from elsewhere and still waits. */
    fun answerImports(keep: Boolean) = plain("answerImports") { put("keep", keep) }

    fun answerFinding(
        id: String,
        verdict: String,
    ) = plain("answerFinding") {
        put("id", id)
        put("verdict", verdict)
    }

    /** Text another assistant knew, to be reviewed sentence by sentence. */
    fun importMemory(text: String) = plain("importMemory") { put("text", text) }

    fun revealItemField(
        id: String,
        field: String,
    ) = plain("revealItemField") {
        put("id", id)
        put("field", field)
    }
}
