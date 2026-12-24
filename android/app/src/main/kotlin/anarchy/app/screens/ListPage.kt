// One list, of the person or ready, on a phone (web/src/things/ListView.svelte): what is in it, who
// else is on it and what changed.
package anarchy.app.screens

import anarchy.app.MainActivity
import anarchy.app.graph
import anarchy.app.ui.Button
import anarchy.app.ui.Choice
import anarchy.app.ui.Confirm
import anarchy.app.ui.Field
import anarchy.app.ui.Header
import anarchy.app.ui.IconButton
import anarchy.app.ui.Look
import anarchy.app.ui.Menu
import anarchy.app.ui.NameSheet
import anarchy.app.ui.Say
import anarchy.app.ui.Sheet
import anarchy.shared.contract.Commands
import anarchy.shared.contract.Item
import anarchy.shared.contract.ListChange
import anarchy.shared.contract.PageCommands
import anarchy.shared.generated.Icons
import anarchy.shared.generated.LetterSizes
import anarchy.shared.look.LocalColors
import anarchy.shared.look.LocalWords
import anarchy.shared.look.pageWords
import anarchy.shared.state.PageQuestions
import anarchy.shared.state.TeamState
import anarchy.shared.state.newId
import anarchy.shared.things.Reader
import anarchy.shared.things.describe
import anarchy.shared.things.doneOn
import anarchy.shared.things.field
import anarchy.shared.things.quantityOf
import anarchy.shared.things.splitMany
import android.content.Intent
import android.net.Uri
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import kotlinx.serialization.builtins.ListSerializer
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import kotlinx.serialization.json.putJsonObject
import java.time.LocalDate

private const val CHANGES_SHOWN = 6

/** When something happened, in a list of the latest. */
@Composable
private fun ago(at: Long): String {
    val pages = pageWords()
    return if (System.currentTimeMillis() - at < 60_000) pages.things_now else anarchy.app.ui.whenOf(at).replaceFirstChar(Char::titlecase)
}

private class ListView(
    val name: String,
    val ready: String?,
    val everybody: Boolean,
)

@Composable
fun ListScreen(
    activity: MainActivity,
    state: TeamState,
    way: Way,
    address: String,
) {
    val w = LocalWords.current
    val pages = pageWords()
    val colors = LocalColors.current
    val ready = address.removePrefix(READY_LIST).takeIf { address.startsWith(READY_LIST) }
    val name = if (ready == null) address else ""
    val kind = ready ?: "entry"
    val count = counted(activity, state)?.let { all -> ownLists(all).find { it.list.equals(name, ignoreCase = true) } }
    val view = ListView(name, ready, count?.everybody ?: true)
    val question = PageQuestions.things(kind, name.takeIf { ready == null })
    val changesAsked = PageQuestions.changes(kind, name)
    LaunchedEffect(state.workspace?.itemsRev, address) {
        activity.graph.tell {
            read(question)
            read(changesAsked)
        }
    }
    val inside =
        remember(state.read[question.name], state.writes) {
            state.things(question.name).filter { one ->
                if (ready != null) one.kind == ready else one.kind == "entry" && one.list.equals(name, ignoreCase = true)
            }
        }
    val changes =
        remember(state.read[changesAsked.name]) {
            state.readAs(changesAsked.name, ListSerializer(ListChange.serializer())).orEmpty()
        }
    val others =
        state.workspace
            ?.people
            .orEmpty()
            .filter { it.id != state.me }
            .map { it.name }

    fun mine(by: String) = by == state.me || by == state.myName
    val marked =
        changes.filter { it.what == "done" && it.latest }.associate { it.id to (it.by to ago(it.at)) }
    val reader = Reader(w, pages, LocalDate.now(), ::mine, marked)
    val open = inside.filter { it.doneAt == null }
    val done = inside.filter { it.doneAt != null }
    val shopping = pages.things_shopping.contains(name.lowercase())
    val title = if (ready != null) pages.things_ready[ready].orEmpty() else name

    var typed by rememberSaveable(address) { mutableStateOf("") }
    var opened by remember { mutableStateOf<Item?>(null) }
    var adding by rememberSaveable { mutableStateOf(false) }
    var naming by rememberSaveable { mutableStateOf(false) }
    var removing by rememberSaveable { mutableStateOf(false) }
    var clearing by rememberSaveable { mutableStateOf(false) }
    var shown by rememberSaveable { mutableStateOf(false) }
    var listing by rememberSaveable { mutableStateOf(false) }
    var cleared by rememberSaveable { mutableStateOf(ArrayList<String>()) }

    fun add() {
        val written = splitMany(typed, w.language)
        if (written.isEmpty()) return
        typed = ""
        activity.graph.tell {
            written.forEach { one ->
                val (words, quantity) = quantityOf(one)
                write(
                    Commands.saveItem(
                        buildJsonObject {
                            put("id", newId())
                            put("version", 0)
                            put("kind", "entry")
                            put("title", words)
                            put("list", name)
                            put("everybody", view.everybody)
                            quantity?.let { putJsonObject("data") { put("quantity", it) } }
                        },
                    ),
                )
            }
        }
    }

    fun mark(
        item: Item,
        value: Boolean,
    ) = activity.graph.tell { write(Commands.finishItem(item.id, value)) }

    fun change(
        to: String? = null,
        everybody: Boolean? = null,
        remove: Boolean = false,
    ) {
        activity.graph.tell { write(PageCommands.changeList(name, to, everybody, remove)) }
        if (remove) way.back() else to?.let { way.replace(Place.Page("listas", it)) }
    }

    val subtitle =
        when {
            ready != null -> ""
            !view.everybody -> pages.things_yours
            others.isEmpty() -> ""
            else -> {
                val last = changes.firstOrNull()
                val by =
                    if (last != null && !mine(last.by)) {
                        val did = changeSaid(pages, last.what, "", last.title.lowercase()).trim()
                        pages.things_lastBy(did, ago(last.at).lowercase())
                    } else {
                        ""
                    }
                pages.things_with(others) + by
            }
        }

    Column(Modifier.fillMaxSize()) {
        Header(title, way::back, subtitle, section = true) {
            IconButton(Icons.ellipsis, pages.things_listMenu, { listing = true }, Modifier.testTag("listMenu"))
        }
        LazyColumn(
            Modifier.fillMaxWidth().weight(1f).padding(horizontal = 16.dp).testTag("list"),
            verticalArrangement = Arrangement.spacedBy(if (ready != null) 10.dp else 4.dp),
        ) {
            item { Line(state) { activity.graph.tell { retryNow() } } }
            item { Failure(state.denied?.let { w.refusal[it] ?: it }.orEmpty()) }
            if (cleared.isNotEmpty()) {
                item {
                    Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(12.dp), Alignment.CenterVertically) {
                        Say(pages.things_clearedCount(cleared.size), Modifier.weight(1f))
                        Button(pages.things_undo, {
                            val ids = cleared
                            activity.graph.tell { ids.forEach { write(PageCommands.undoItem(it)) } }
                            cleared = ArrayList()
                        }, look = Look.Quiet)
                    }
                }
            }
            if (inside.isEmpty()) item { Say(pages.things_emptyList, color = colors.muted) }

            fun group(
                things: List<Item>,
                heading: String?,
                clear: Boolean,
            ) {
                if (things.isEmpty()) return
                if (heading != null) {
                    item(key = heading) {
                        Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                            Say(heading, Modifier.weight(1f), LetterSizes.s13, colors.muted, FontWeight.Medium)
                            if (clear) Button(pages.things_clear, { clearing = true }, look = Look.Quiet, height = 44.dp)
                        }
                    }
                }
                items(things, key = { it.id }) { item ->
                    val row = describe(item, reader)
                    ThingRow(
                        row,
                        open =
                            when {
                                !state.participates -> null
                                item.kind == "habit" -> ({ mark(item, !item.doneOn(LocalDate.now())) })
                                else -> ({ opened = item })
                            },
                        mark = if (state.participates) ({ mark(item, it) }) else null,
                    ) { End(activity, state, item) { opened = item } }
                }
            }
            group(open, pages.things_missing.takeIf { ready == null }, false)
            group(done, if (shopping && ready == null) pages.things_inCart else pages.things_doneTitle, ready == null && state.participates)
        }
        if (state.participates) {
            Row(
                Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 8.dp),
                Arrangement.spacedBy(8.dp),
                Alignment.CenterVertically,
            ) {
                if (ready == null) {
                    Field(typed, { typed = it }, pages.things_composerShort, Modifier.weight(1f).testTag("listText"), onDone = ::add)
                    IconButton(
                        Icons.arrowUp,
                        w.send,
                        ::add,
                        Modifier.testTag("listAdd"),
                        size = 48.dp,
                        fill = colors.strong,
                        ink = colors.onStrong,
                    )
                } else {
                    Button(pages.things_kinds_add[ready].orEmpty(), { adding = true }, Modifier.weight(1f).testTag("addThing"))
                }
            }
        }
        Tabs(way, state.workspace?.requests?.size ?: 0)
    }

    if (listing) {
        val choices =
            listOf(Choice(pages.things_changed, Icons.history) { shown = true }) +
                if (state.participates && ready == null) {
                    listOf(
                        Choice(pages.things_rename, Icons.pencil) { naming = true },
                        Choice(if (view.everybody) pages.things_onlyMine else pages.things_share, Icons.users) {
                            change(everybody = !view.everybody)
                        },
                        Choice(pages.things_removeList, Icons.trash, danger = true) { removing = true },
                    )
                } else {
                    emptyList()
                }
        Menu(pages.things_listMenu, choices, { listing = false })
    }
    if (naming) NameSheet(pages.things_rename, name, { naming = false }) { if (it != name) change(to = it) }
    if (removing) {
        Confirm(
            Icons.trash,
            w.form_removeTitle(name),
            pages.things_removeListText,
            w.form_removeConfirm(name),
            { change(remove = true) },
            { removing = false },
        )
    }
    if (clearing) {
        Confirm(
            Icons.trash,
            pages.things_clearTitle(done.size),
            pages.things_clearText,
            pages.things_clear,
            {
                val ids = ArrayList(done.map { it.id })
                activity.graph.tell { ids.forEach { write(Commands.removeItem(it)) } }
                cleared = ids
            },
            { clearing = false },
        )
    }
    if (shown) Changed(activity, state, changes) { shown = false }
    if (adding) ThingForm(activity, state, listOf(kind), null, { adding = false })
    opened?.let { ThingForm(activity, state, listOf(it.kind), it, { opened = null }) }
}

private fun changeSaid(
    pages: anarchy.shared.generated.PageWords,
    what: String,
    who: String,
    title: String,
): String =
    when (what) {
        "added" -> pages.things_changes_added(who, title)
        "done" -> pages.things_changes_done(who, title)
        "undone" -> pages.things_changes_undone(who, title)
        "removed" -> pages.things_changes_removed(who, title)
        else -> pages.things_changes_changed(who, title)
    }

/** What a row offers at its end, by its kind. */
@Composable
private fun End(
    activity: MainActivity,
    state: TeamState,
    item: Item,
    change: () -> Unit,
) {
    val pages = pageWords()
    val address = item.field("address")

    fun finish() = activity.graph.tell { write(Commands.finishItem(item.id, true)) }
    when {
        item.kind == "contact" -> {
            val phone =
                (item.data["phones"] as? kotlinx.serialization.json.JsonArray)
                    ?.firstOrNull()
                    ?.let { (it as? kotlinx.serialization.json.JsonPrimitive)?.content }
            if (phone != null) {
                IconButton(Icons.phone, pages.things_call(item.title), {
                    activity.startActivity(Intent(Intent.ACTION_DIAL, Uri.fromParts("tel", phone, null)))
                })
            }
        }
        item.kind == "bookmark" && address.startsWith("http") ->
            IconButton(Icons.arrowUpRight, pages.things_openNamed(item.title), { open(activity, address) })
    }
    if (!state.participates) return
    when {
        item.kind == "bookmark" && item.doneAt == null -> Button(pages.things_read, ::finish, height = 44.dp)
        item.kind == "upkeep" && item.doneAt == null -> Button(pages.things_doneButton, ::finish, height = 44.dp)
        item.kind == "habit" -> IconButton(Icons.ellipsis, pages.things_changeNamed(item.title), change)
    }
}

/** A link from outside is opened by the browser only. */
internal fun open(
    activity: MainActivity,
    address: String,
) {
    runCatching {
        activity.startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(address)).addCategory(Intent.CATEGORY_BROWSABLE))
    }
}

/** What was done to a list and by whom, the latest first, with the way back. */
@Composable
private fun Changed(
    activity: MainActivity,
    state: TeamState,
    changes: List<ListChange>,
    onClose: () -> Unit,
) {
    val pages = pageWords()
    val colors = LocalColors.current
    Sheet(pages.things_changed, onClose) {
        if (changes.isEmpty()) Say(pages.things_nothingChanged, size = LetterSizes.s13, color = colors.muted)
        changes.take(CHANGES_SHOWN).forEach { change ->
            val who = if (change.by == state.me || change.by == state.myName) pages.things_you else change.by
            val said = changeSaid(pages, change.what, who, change.title.lowercase())
            Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(8.dp), Alignment.CenterVertically) {
                Column(Modifier.weight(1f)) {
                    Say(said, weight = FontWeight.Medium)
                    Say(ago(change.at), size = LetterSizes.s13, color = colors.muted)
                }
                if (change.latest && state.participates) {
                    Button(pages.things_undo, {
                        activity.graph.tell { write(PageCommands.undoItem(change.id)) }
                    }, look = Look.Quiet)
                }
            }
        }
    }
}
