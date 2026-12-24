// The things a quick note turns into, as the web keeps them (web/src/things/QuickNote.svelte).
package anarchy.shared.things

import anarchy.shared.state.newId
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonObjectBuilder
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import kotlinx.serialization.json.putJsonObject

/** The kind of the things of a note. */
val Understood.kind: String
    get() =
        when (this) {
            is Understood.Entries -> "entry"
            is Understood.Reminder -> "reminder"
            is Understood.Paid -> kind
        }

private fun thing(
    kind: String,
    title: String,
    more: JsonObjectBuilder.() -> Unit,
): JsonObject =
    buildJsonObject {
        put("id", newId())
        put("version", 0)
        put("kind", kind)
        put("title", title)
        more()
    }

/**
 * What `saveItem` is given. `list` is where entries go, `category` names an expense's one, and
 * `spoken` says it was heard rather than written.
 */
fun Understood.things(
    list: String,
    category: (String) -> String?,
    spoken: Boolean,
): List<JsonObject> =
    when (this) {
        is Understood.Entries ->
            titles.map {
                thing(kind, it) {
                    put("list", list)
                    put("everybody", true)
                }
            }
        is Understood.Reminder -> listOf(thing(kind, title) { day?.let { put("date", it.toString()) } })
        is Understood.Paid -> {
            val named = this.category?.let(category)
            listOf(
                thing(kind, title) {
                    putJsonObject("data") {
                        putJsonObject("amount") {
                            put("cents", cents)
                            put("currency", currency)
                        }
                        if (kind == "expense") {
                            put("from", if (spoken) "voice" else "written")
                            named?.let { put("category", it) }
                        }
                    }
                    day?.let { put("date", it.toString()) }
                },
            )
        }
    }
