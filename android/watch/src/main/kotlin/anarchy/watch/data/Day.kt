// The things of today and what comes of them, as last read: what the screens of the day, the card
// of the face and the complications show without a connection.
package anarchy.watch.data

import anarchy.shared.contract.Agenda
import anarchy.shared.contract.CalendarEvent
import anarchy.shared.contract.Commands
import anarchy.shared.contract.Item
import anarchy.shared.contract.PAGE_OF_THINGS
import anarchy.shared.contract.Wire
import anarchy.shared.state.Session
import anarchy.watch.glance.Glances
import android.content.Context
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.core.content.edit
import kotlinx.serialization.builtins.ListSerializer
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.jsonArray
import java.time.LocalDate

/** How many pages of things are read at most: what matters today is in the first of them. */
private const val MOST_PAGES = 5

private val ITEMS = ListSerializer(Item.serializer())
private val EVENTS = ListSerializer(CalendarEvent.serializer())

/** One of the fields of the kind of a thing, as words. */
fun Item.field(name: String): String? = (data[name] as? JsonPrimitive)?.contentOrNull

fun Item.words(name: String): List<String> =
    data[name]?.let { held: JsonElement -> runCatching { held.jsonArray.map { (it as JsonPrimitive).content } }.getOrNull() }.orEmpty()

/** The money of a bill, as the server keeps it: cents and the currency. */
fun Item.amount(): Pair<Long, String>? {
    val held = data["amount"] as? JsonObject ?: return null
    val cents = (held["cents"] as? JsonPrimitive)?.contentOrNull?.toLongOrNull() ?: return null
    return cents to ((held["currency"] as? JsonPrimitive)?.contentOrNull ?: "")
}

/** A day as the server writes it. */
fun today(): String = LocalDate.now().toString()

class Day(
    private val context: Context,
) {
    private val kept = context.getSharedPreferences("day", Context.MODE_PRIVATE)

    /** Not done, of every kind. */
    var items by mutableStateOf(read("items", ITEMS))
        private set

    /** What the calendars have today. */
    var events by mutableStateOf(read("events", EVENTS))
        private set

    private fun <T> read(
        name: String,
        serializer: kotlinx.serialization.KSerializer<List<T>>,
    ): List<T> =
        kept.getString(name, null)?.let { runCatching { Wire.decodeFromString(serializer, it) }.getOrNull() }.orEmpty()

    /** Asks for it again. Called in the thread of the session. */
    fun ask(session: Session) {
        page(session, 0, emptyList())
        val day = today()
        session.ask(Commands.agenda(day, day)) { reply ->
            val agenda = reply.body["agenda"]?.let { Wire.decodeFromJsonElement(Agenda.serializer(), it) }
            if (agenda != null) {
                events = agenda.events
                keep("events", Wire.encodeToString(EVENTS, events))
            }
        }
    }

    private fun page(
        session: Session,
        number: Int,
        before: List<Item>,
    ) {
        session.ask(Commands.items(number, done = false)) { reply ->
            val some = reply.body["items"]?.let { Wire.decodeFromJsonElement(ITEMS, it) } ?: return@ask
            val all = before + some
            if (some.size == PAGE_OF_THINGS && number + 1 < MOST_PAGES) {
                page(session, number + 1, all)
            } else {
                items = all
                keep("items", Wire.encodeToString(ITEMS, all))
            }
        }
    }

    /** What the person did to a thing shows at once; the server is asked again afterwards. */
    fun change(
        id: String,
        how: (Item) -> Item,
    ) {
        items = items.map { if (it.id == id) how(it) else it }
        keep("items", Wire.encodeToString(ITEMS, items))
    }

    fun forget() {
        kept.edit { clear() }
        items = emptyList()
        events = emptyList()
    }

    /** The face is told of what changed, and never asks by itself. */
    private fun keep(
        name: String,
        value: String,
    ) {
        if (kept.getString(name, null) == value) return
        kept.edit { putString(name, value) }
        Glances.update(context)
    }
}
