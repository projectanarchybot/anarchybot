// "Anotar": one field for everything, read by rules before it is kept (web/src/things/QuickNote.svelte).
// Every page that notes uses this one.
package anarchy.app.screens

import anarchy.app.MainActivity
import anarchy.app.graph
import anarchy.app.ui.Button
import anarchy.app.ui.Field
import anarchy.app.ui.Say
import anarchy.app.ui.Sheet
import anarchy.app.ui.Submit
import anarchy.shared.contract.Commands
import anarchy.shared.contract.KindCount
import anarchy.shared.generated.LetterSizes
import anarchy.shared.glance.money
import anarchy.shared.look.LocalColors
import anarchy.shared.look.LocalWords
import anarchy.shared.look.pageWords
import anarchy.shared.state.PageQuestions
import anarchy.shared.state.TeamState
import anarchy.shared.state.newId
import anarchy.shared.things.Money
import anarchy.shared.things.Understood
import anarchy.shared.things.dayLabel
import anarchy.shared.things.lookOf
import anarchy.shared.things.understand
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import kotlinx.serialization.builtins.ListSerializer
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import java.time.LocalDate

@Composable
fun NoteSheet(
    activity: MainActivity,
    state: TeamState,
    way: Way,
    onClose: () -> Unit,
) {
    val w = LocalWords.current
    val pages = pageWords()
    val colors = LocalColors.current
    var typed by rememberSaveable { mutableStateOf("") }
    var changing by rememberSaveable { mutableStateOf(false) }
    LaunchedEffect(state.workspace?.itemsRev) { activity.graph.tell { read(PageQuestions.lists) } }
    val lists =
        remember(state.read["itemLists"]) {
            state.readAs("itemLists", ListSerializer(KindCount.serializer())).orEmpty()
        }
    val named = lists.filter { it.kind == "entry" || it.kind == "list" }
    val today = LocalDate.now()
    val read = typed.trim().takeIf { it.isNotEmpty() }?.let { understand(it, w.language, today, named.map { one -> one.list }) }

    /** The list the entries go to: the one named, or the one for shopping. */
    fun listFor(entry: Understood.Entries) =
        entry.list
            ?: named.find { pages.things_shopping.contains(it.list.lowercase()) }?.list
            ?: pages.things_shoppingList

    fun things(one: Understood): List<Begun> =
        when (one) {
            is Understood.Entries -> {
                val list = listFor(one)
                val everybody = named.find { it.list == list }?.everybody ?: true
                one.titles.map { Begun(it, list = list, everybody = everybody) }
            }
            is Understood.Reminder -> listOf(Begun(one.title, day = one.day?.toString().orEmpty()))
            is Understood.Paid -> {
                val amount =
                    buildJsonObject {
                        put("cents", one.cents)
                        put("currency", one.currency)
                    }
                val data =
                    buildMap {
                        put("amount", amount)
                        if (one.kind == "expense") {
                            put("from", JsonPrimitive("written"))
                            one.category?.let { key -> put("category", JsonPrimitive(pages.things_categories[key].orEmpty())) }
                        }
                    }
                listOf(Begun(one.title, data, one.day?.toString().orEmpty()))
            }
        }

    fun kindOf(one: Understood) =
        when (one) {
            is Understood.Entries -> "entry"
            is Understood.Reminder -> "reminder"
            is Understood.Paid -> one.kind
        }

    if (changing && read != null) {
        val first = things(read).first()
        ThingForm(activity, state, listOf(kindOf(read)), null, onClose, first, photo = { askHelper(state, way, "recibo") })
        return
    }

    val line =
        read?.let { one ->
            val name = pages.things_kinds_name[kindOf(one)].orEmpty()
            val said = { day: LocalDate? -> day?.let { dayLabel(w, pages, it, today).lowercase() } ?: pages.things_noDate }
            when (one) {
                is Understood.Entries -> one.titles.joinToString(", ") to "$name, ${listFor(one)}"
                is Understood.Reminder -> one.title to "$name, ${said(one.day)}"
                is Understood.Paid -> {
                    val category = one.category?.let { pages.things_categories[it] }
                    "${one.title}, ${w.money(Money(one.cents, one.currency))}" to
                        listOfNotNull(name, said(one.day), category).joinToString(", ")
                }
            }
        }

    fun save() {
        val one = read ?: return
        val kind = kindOf(one)
        val made =
            things(one).map { begun ->
                buildJsonObject {
                    put("id", newId())
                    put("version", 0)
                    put("kind", kind)
                    put("title", begun.title)
                    if (begun.list.isNotEmpty()) put("list", begun.list)
                    begun.everybody?.let { put("everybody", it) }
                    if (begun.data.isNotEmpty()) put("data", JsonObject(begun.data))
                    if (begun.day.isNotEmpty()) put("date", begun.day)
                }
            }
        activity.graph.tell { made.forEach { write(Commands.saveItem(it)) } }
        onClose()
    }

    Sheet(pages.things_note, onClose) {
        Field(typed, { typed = it }, pages.things_note, Modifier.testTag("noteText"), onDone = ::save)
        if (read != null && line != null) {
            val (title, sub) = line
            val look = lookOf(kindOf(read))
            Row(
                Modifier
                    .fillMaxWidth()
                    .heightIn(min = 60.dp)
                    .clip(RoundedCornerShape(18.dp))
                    .background(colors.field)
                    .clickable(role = Role.Button) { changing = true }
                    .semantics { contentDescription = pages.things_changeNamed("$title, $sub") }
                    .padding(horizontal = 14.dp, vertical = 8.dp),
                Arrangement.spacedBy(12.dp),
                Alignment.CenterVertically,
            ) {
                Tile(look.first, look.second)
                Column(Modifier.weight(1f)) {
                    Say(title, weight = FontWeight.SemiBold, lines = 2)
                    Say(sub, size = LetterSizes.s13, color = colors.muted, lines = 2)
                }
            }
        }
        Button(pages.things_usePhoto, {
            onClose()
            askHelper(state, way, "recibo")
        }, Modifier.fillMaxWidth(), height = 44.dp)
        Submit(pages.things_keep, ::save, Modifier.testTag("saveNote"), enabled = read != null)
    }
}
