// What the pages opened from the apps ask of the server, apart from what every screen asks
// (Commands.kt). The names are those of `Command` in crates/server/src/wire.rs, which a test holds
// this against.
package anarchy.shared.contract

import kotlinx.serialization.json.put

/** Every command of these pages. */
internal val PAGE_COMMANDS = listOf("startMenu", "itemLists", "itemChanges", "undoItem", "changeList")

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
}
