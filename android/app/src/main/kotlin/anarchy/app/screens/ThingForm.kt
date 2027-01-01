// The form of a thing, the one of every kind: what it asks comes from the table of the web
// (web/src/things/ItemForm.svelte).
package anarchy.app.screens

import anarchy.app.MainActivity
import anarchy.app.graph
import anarchy.app.ui.Button
import anarchy.app.ui.Confirm
import anarchy.app.ui.Field
import anarchy.app.ui.IconButton
import anarchy.app.ui.Look
import anarchy.app.ui.Option
import anarchy.app.ui.Segmented
import anarchy.app.ui.Sheet
import anarchy.app.ui.Submit
import anarchy.app.ui.Switch
import anarchy.app.ui.dayFor
import anarchy.app.ui.dayPicker
import anarchy.app.ui.timePicker
import anarchy.shared.contract.Commands
import anarchy.shared.contract.Item
import anarchy.shared.generated.Categories
import anarchy.shared.generated.FormField
import anarchy.shared.generated.Icons
import anarchy.shared.generated.Kinds
import anarchy.shared.look.LocalWords
import anarchy.shared.look.pageWords
import anarchy.shared.state.TeamState
import anarchy.shared.state.newId
import anarchy.shared.things.amount
import anarchy.shared.things.centsOf
import anarchy.shared.things.clockTime
import anarchy.shared.things.homeCurrency
import anarchy.shared.things.readNumber
import anarchy.shared.things.typedAmount
import anarchy.shared.things.typedNumber
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.doubleOrNull
import kotlinx.serialization.json.put
import java.time.LocalDate

/** What a new thing begins with. */
@Serializable
data class Begun(
    val title: String = "",
    val data: Map<String, JsonElement> = emptyMap(),
    val day: String = "",
    val list: String = "",
    val everybody: Boolean? = null,
)

/** What the person has open in the form: a new thing of these kinds, or one that is there. */
@Serializable
class Writing(
    val kinds: List<String>,
    val item: Item? = null,
    val start: Begun = Begun(),
)

private fun textOf(value: JsonElement?): String =
    when (value) {
        is JsonArray -> value.joinToString(", ") { textOf(it) }
        is JsonPrimitive -> value.content.takeIf { value !is JsonNull }.orEmpty()
        else -> ""
    }

private fun numberOf(value: JsonElement): Double? = (value as? JsonPrimitive)?.takeIf { !it.isString }?.doubleOrNull

/** `kinds` are those a new one may be, the first chosen. */
@Composable
fun ThingForm(
    activity: MainActivity,
    state: TeamState,
    kinds: List<String>,
    item: Item?,
    onClose: () -> Unit,
    start: Begun = Begun(),
    /** Asks a bot to read a picture of a receipt, where there is one to ask. */
    photo: (() -> Unit)? = null,
) {
    val w = LocalWords.current
    val pages = pageWords()
    // What the dialog opened with, not what arrives while it is filled in.
    val opened = remember { item }
    var kind by rememberSaveable { mutableStateOf(opened?.kind ?: kinds.first()) }
    val look = Kinds[kind] ?: return
    val data = remember { opened?.data ?: JsonObject(start.data) }
    var title by rememberSaveable { mutableStateOf(opened?.title ?: start.title) }
    // Today whatever the kind: the one chosen afterwards may be one that has a day.
    var day by rememberSaveable { mutableStateOf(opened?.day ?: start.day.ifEmpty { LocalDate.now().toString() }) }
    var insist by rememberSaveable { mutableStateOf(opened?.insist ?: false) }
    var ring by rememberSaveable { mutableStateOf(opened?.ring != null) }
    var removing by rememberSaveable { mutableStateOf(false) }
    var values by rememberSaveable {
        mutableStateOf<Map<String, String>>(
            HashMap(
                data.entries.associate { (name, value) ->
                    name to
                        if (name == "amount") {
                            opened?.amount?.let { typedAmount(it.cents, w.language) }
                                ?: (value as? JsonObject)?.get("cents")?.let { typedAmount(textOf(it).toLong(), w.language) }.orEmpty()
                        } else {
                            numberOf(value)?.let { typedNumber(it, w.language) } ?: textOf(value)
                        }
                },
            ),
        )
    }
    var times by rememberSaveable { mutableStateOf<List<String>>(ArrayList((data["times"] as? JsonArray).orEmpty().map(::textOf))) }

    fun value(field: FormField): JsonElement {
        val typed = values[field.name].orEmpty().trim()
        return when {
            field.type == "times" -> if (times.isEmpty()) JsonNull else JsonArray(times.map(::JsonPrimitive))
            field.type == "every" -> JsonPrimitive(typed.ifEmpty { "month" })
            typed.isEmpty() -> JsonNull
            field.type == "money" ->
                centsOf(typed)?.let { cents ->
                    val currency = textOf((data["amount"] as? JsonObject)?.get("currency")).ifEmpty { homeCurrency(w.language) }
                    buildJsonObject {
                        put("cents", cents)
                        put("currency", currency)
                    }
                } ?: JsonNull
            field.type == "number" -> readNumber(typed, w.language)?.let { JsonPrimitive(it.toDouble()) } ?: JsonNull
            field.type == "texts" ->
                JsonArray(
                    typed
                        .split(',')
                        .map { it.trim() }
                        .filter { it.isNotEmpty() }
                        .map(::JsonPrimitive),
                )
            else -> JsonPrimitive(typed)
        }
    }

    fun save() {
        val fields = look.fields.associate { it.name to value(it) }.filterValues { opened != null || it !is JsonNull }
        // Where a new spending came from is not asked: what was not said aloud was written.
        val came =
            if (kind == "expense" && opened == null) mapOf("from" to (start.data["from"] ?: JsonPrimitive("written"))) else emptyMap()
        val thing =
            buildJsonObject {
                put("title", title.trim())
                put("data", JsonObject(fields + came))
                if (look.day != null && day != opened?.day.orEmpty()) put("date", day)
                if (look.insists) put("insist", insist)
                if (look.rings && ring != (opened?.ring != null)) put("ring", ring)
                put("id", opened?.id ?: newId())
                put("version", opened?.version ?: 0)
                if (opened == null) {
                    put("kind", kind)
                    if (start.list.isNotEmpty()) put("list", start.list)
                    start.everybody?.let { put("everybody", it) }
                }
            }
        activity.graph.tell { write(Commands.saveItem(thing)) }
        onClose()
    }

    val name = pages.things_kinds_name[kind].orEmpty()
    Sheet((if (opened == null) pages.things_kinds_add[kind] else pages.things_kinds_change[kind]).orEmpty(), onClose) {
        if (opened == null && kinds.size > 1) {
            Segmented(pages.things_which, kinds.map { it to pages.things_kinds_name[it].orEmpty() }, kind, { kind = it })
        }
        Label(pages.things_kinds_title[kind].orEmpty())
        Field(title, { title = it.take(TITLE_MOST) }, pages.things_kinds_title[kind].orEmpty(), Modifier.testTag("thingName"))
        look.fields.forEach { field ->
            val label = pages.things_fields[field.name] ?: name
            when (field.type) {
                "times" -> {
                    Label(label)
                    var another by rememberSaveable { mutableStateOf("") }
                    val pick =
                        timePicker(another) {
                            if (it !in times) times = ArrayList((times + it).sorted())
                        }
                    FlowRow(Modifier.fillMaxWidth(), Arrangement.spacedBy(8.dp), itemVerticalAlignment = Alignment.CenterVertically) {
                        times.forEach { time ->
                            Button(
                                clockTime(time),
                                { times = ArrayList(times - time) },
                                Modifier.semantics { contentDescription = pages.things_dropTime(clockTime(time)) },
                                height = 40.dp,
                            )
                        }
                        IconButton(Icons.plus, pages.things_addTime, pick, Modifier.testTag("addTime"))
                    }
                }
                "every" ->
                    Segmented(
                        label,
                        listOf("month" to pages.things_monthly, "year" to pages.things_yearly),
                        values[field.name]?.ifEmpty { null } ?: "month",
                        { values = HashMap(values + (field.name to it)) },
                    )
                "category" -> {
                    Label(label)
                    val chosen = values[field.name].orEmpty()
                    val known = Categories.map { pages.things_categories[it.key].orEmpty() }
                    val options = listOf("") + known + listOfNotNull(chosen.takeIf { it.isNotEmpty() && it !in known })
                    options.forEach { option ->
                        Option(option.ifEmpty { pages.things_noCategory }, option == chosen, {
                            values = HashMap(values + (field.name to option))
                        })
                    }
                }
                "date" -> {
                    Label(label)
                    val chosen = values[field.name].orEmpty()
                    val pick = dayPicker(chosen) { values = HashMap(values + (field.name to it)) }
                    Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(8.dp)) {
                        Button(if (chosen.isEmpty()) label else w.dayFor(chosen), pick, Modifier.weight(1f))
                        if (chosen.isNotEmpty()) {
                            Button(w.remove, { values = HashMap(values - field.name) }, look = Look.Quiet)
                        }
                    }
                }
                else -> {
                    Label(label)
                    Field(
                        values[field.name].orEmpty(),
                        { values = HashMap(values + (field.name to it)) },
                        label,
                        Modifier.testTag("field-${field.name}"),
                        keyboard = if (field.type == "money" || field.type == "number") KeyboardType.Decimal else KeyboardType.Text,
                    )
                }
            }
        }
        if (look.day != null) {
            val label = if (look.day == "due") pages.things_due else pages.things_when
            Label(label)
            Button(if (day.isEmpty()) label else w.dayFor(day), dayPicker(day) { day = it }, Modifier.fillMaxWidth())
        }
        if (look.insists) Switch(pages.things_insist, insist, pages.things_insistHelp) { insist = it }
        if (look.rings && state.workspace?.calls == true) {
            Switch(pages.things_ringMe, ring, pages.things_ringMeHelp) { ring = it }
        }
        if (kind == "expense" && opened == null && photo != null) {
            Button(pages.things_usePhoto, {
                onClose()
                photo()
            }, Modifier.fillMaxWidth(), height = 44.dp)
        }
        Submit(pages.things_keep, ::save, Modifier.testTag("saveThing"), enabled = title.isNotBlank())
        if (opened != null) {
            FlowRow(Modifier.fillMaxWidth(), Arrangement.spacedBy(8.dp)) {
                Button(w.remove, { removing = true }, look = Look.Quiet)
                if (kind == "bill" && opened.doneAt == null) {
                    Button(pages.things_markPaid, {
                        activity.graph.tell { write(Commands.finishItem(opened.id, true)) }
                        onClose()
                    }, look = Look.Quiet)
                }
            }
        }
    }
    if (removing && opened != null) {
        Confirm(
            Icons.trash,
            w.form_removeTitle(opened.title),
            pages.things_removeText,
            w.form_removeConfirm(opened.title),
            {
                activity.graph.tell { write(Commands.removeItem(opened.id)) }
                onClose()
            },
            { removing = false },
        )
    }
}
