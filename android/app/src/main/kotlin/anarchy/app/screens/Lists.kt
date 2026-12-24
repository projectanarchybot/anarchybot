// Lists on a phone (web/src/things/ListsPage.svelte): the person's own, the ready ones and the search
// of everything.
package anarchy.app.screens

import anarchy.app.MainActivity
import anarchy.app.graph
import anarchy.app.ui.Card
import anarchy.app.ui.Field
import anarchy.app.ui.IconButton
import anarchy.app.ui.NameSheet
import anarchy.app.ui.Say
import anarchy.shared.contract.Commands
import anarchy.shared.contract.Item
import anarchy.shared.contract.KindCount
import anarchy.shared.generated.Art
import anarchy.shared.generated.Icons
import anarchy.shared.generated.Kinds
import anarchy.shared.generated.LetterSizes
import anarchy.shared.generated.ReadyKinds
import anarchy.shared.look.BotFace
import anarchy.shared.look.Icon
import anarchy.shared.look.LocalColors
import anarchy.shared.look.LocalWords
import anarchy.shared.look.named
import anarchy.shared.look.pageWords
import anarchy.shared.state.PageQuestions
import anarchy.shared.state.TeamState
import anarchy.shared.state.newId
import anarchy.shared.things.Reader
import anarchy.shared.things.describe
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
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
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import kotlinx.serialization.builtins.ListSerializer
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import java.time.LocalDate

/** What the address of a ready list begins with, as on the web. */
internal const val READY_LIST = "@"

private val OWN_TONES = listOf("violet", "blue", "pink", "green", "orange", "yellow")

/** One line of the index: a list, how much of it waits and whether others are on it. */
private class ListEntry(
    val address: String,
    val name: String,
    val tone: String,
    val icon: Art,
    val count: Int,
    val everybody: Boolean,
)

/** The lists of the person, each once whatever the case it was written in. */
internal fun ownLists(counts: List<KindCount>): List<KindCount> {
    val found = LinkedHashMap<String, KindCount>()
    counts.filter { it.kind == "entry" || it.kind == "list" }.forEach { one ->
        val key = one.list.lowercase()
        val known = found[key]
        val open = if (one.kind == "entry") one.open else 0
        found[key] =
            one.copy(
                open = open + (known?.open ?: 0),
                everybody = one.everybody || known?.everybody == true,
            )
    }
    return found.values.toList()
}

@Composable
internal fun counted(
    activity: MainActivity,
    state: TeamState,
): List<KindCount>? {
    LaunchedEffect(state.workspace?.itemsRev) { activity.graph.tell { read(PageQuestions.lists) } }
    return remember(state.read["itemLists"], state.writes) {
        state.readAs("itemLists", ListSerializer(KindCount.serializer()))
    }
}

@Composable
fun ListsScreen(
    activity: MainActivity,
    state: TeamState,
    way: Way,
) {
    val w = LocalWords.current
    val pages = pageWords()
    val colors = LocalColors.current
    val counts = counted(activity, state)
    var searching by rememberSaveable { mutableStateOf(false) }
    var words by rememberSaveable { mutableStateOf("") }
    var creating by rememberSaveable { mutableStateOf(false) }
    var noting by rememberSaveable { mutableStateOf(false) }
    val text = words.trim()
    LaunchedEffect(text, state.workspace?.itemsRev) {
        if (text.isNotEmpty()) activity.graph.tell { read(PageQuestions.found(text)) }
    }

    fun create(
        name: String,
        everybody: Boolean,
    ) {
        val list =
            buildJsonObject {
                put("id", newId())
                put("version", 0)
                put("kind", "list")
                put("title", name)
                put("list", name)
                put("everybody", everybody)
            }
        activity.graph.tell { write(Commands.saveItem(list)) }
        way.go(Place.Page("listas", name))
    }

    val own =
        ownLists(counts.orEmpty()).mapIndexed { at, one ->
            val icon =
                when {
                    pages.things_shopping.contains(one.list.lowercase()) -> Icons.shoppingBasket
                    at % OWN_TONES.size == 1 -> Icons.luggage
                    else -> Icons.gift
                }
            ListEntry(one.list, one.list, OWN_TONES[at % OWN_TONES.size], icon, one.open, one.everybody)
        }
    val ready =
        ReadyKinds.map { kind ->
            val of = counts.orEmpty().filter { it.kind == kind }
            // What is kept to be had is counted whole; what waits, only what still does.
            val count = of.sumOf { if (kind == "contact" || kind == "habit") it.total else it.open }
            val look = Kinds.getValue(kind)
            ListEntry(READY_LIST + kind, pages.things_ready[kind].orEmpty(), look.tone, look.icon, count, of.any { it.everybody })
        }

    val actions =
        @Composable {
            IconButton(Icons.search, pages.things_searchAll, {
                searching = !searching
                words = ""
            }, size = 44.dp)
            if (state.participates) {
                IconButton(
                    Icons.plus,
                    pages.things_note,
                    { noting = true },
                    Modifier.testTag("note"),
                    size = 44.dp,
                    fill = colors.strong,
                    ink = colors.onStrong,
                )
            }
        }
    Section(w.apps["listas"].orEmpty(), way, state, actions) {
        LazyColumn(
            Modifier.fillMaxWidth().weight(1f).padding(horizontal = 16.dp).testTag("lists"),
            verticalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            item { Line(state) { activity.graph.tell { retryNow() } } }
            item { Failure(state.denied?.let { w.refusal[it] ?: it }.orEmpty()) }
            if (searching) {
                item { Field(words, { words = it }, pages.things_searchAll, leading = Icons.search) }
            }
            if (searching && text.isNotEmpty()) {
                val found = state.things("found")
                if (found.isEmpty()) item { Say(pages.things_nothingFound, color = colors.muted) }
                items(found, key = { it.id }) { thing -> Found(state, way, thing) }
            } else {
                item {
                    Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                        Say(pages.things_yourLists, Modifier.weight(1f), LetterSizes.s13, colors.muted, FontWeight.Medium)
                        if (state.participates) {
                            IconButton(Icons.plus, pages.things_createList, { creating = true }, Modifier.testTag("createList"), size = 44.dp)
                        }
                    }
                }
                items(own, key = { "own-${it.address}" }) { one -> Entrance(one) { way.go(Place.Page("listas", one.address)) } }
                item { Say(pages.things_readyLists, size = LetterSizes.s13, color = colors.muted, weight = FontWeight.Medium) }
                items(ready, key = { it.address }) { one -> Entrance(one) { way.go(Place.Page("listas", one.address)) } }
                val nothing = counts != null && own.isEmpty() && ready.all { it.count == 0 }
                if (nothing && state.participates) {
                    item {
                        Examples(
                            pages.things_examplesTitle,
                            state,
                            pages.things_listExamples_name.zip(pages.things_listExamples_detail),
                        ) { create(it, true) }
                    }
                }
            }
        }
    }
    if (creating) NameSheet(pages.things_createList, "", { creating = false }) { create(it, false) }
    if (noting) NoteSheet(activity, state, way) { noting = false }
}

/** A list in the index, the whole line a way into it. */
@Composable
private fun Entrance(
    line: ListEntry,
    open: () -> Unit,
) {
    val colors = LocalColors.current
    val shape = RoundedCornerShape(18.dp)
    Row(
        Modifier
            .fillMaxWidth()
            .heightIn(min = 56.dp)
            .clip(shape)
            .background(colors.panel)
            .border(1.dp, colors.line, shape)
            .clickable(role = Role.Button, onClick = open)
            .padding(horizontal = 10.dp, vertical = 6.dp),
        Arrangement.spacedBy(12.dp),
        Alignment.CenterVertically,
    ) {
        Tile(line.icon, line.tone)
        Say(line.name, Modifier.weight(1f), LetterSizes.s16, weight = FontWeight.Medium, lines = 2)
        if (line.everybody) Icon(Icons.users, colors.muted, size = 15.dp)
        Say(line.count.toString(), size = LetterSizes.s13, color = colors.muted)
    }
}

/** One thing found by the search: a touch goes where it is kept. */
@Composable
private fun Found(
    state: TeamState,
    way: Way,
    thing: Item,
) {
    val w = LocalWords.current
    val pages = pageWords()
    val view = describe(thing, Reader(w, pages, LocalDate.now(), { it == state.me || it == state.myName }))
    ThingRow(view, open = {
        val conversation = thing.conversationId
        when {
            thing.kind == "meal" && conversation != null -> way.go(Place.Chat(conversation))
            thing.kind == "task" -> way.tab(Place.Board)
            else -> way.go(Place.Page("listas", if (thing.kind == "entry") thing.list else READY_LIST + thing.kind))
        }
    })
}

/** Ready things to begin with: a touch makes it, with nobody chosen for the person. */
@Composable
internal fun Examples(
    label: String,
    state: TeamState,
    examples: List<Pair<String, String>>,
    use: (String) -> Unit,
) {
    val colors = LocalColors.current
    val helper = state.bots.firstOrNull() ?: return
    Column(Modifier.fillMaxWidth(), Arrangement.spacedBy(8.dp)) {
        Say(label, size = LetterSizes.s13, color = colors.muted, weight = FontWeight.Medium)
        examples.forEach { (name, detail) ->
            Card(Modifier.clickable(role = Role.Button) { use(name) }) {
                Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(12.dp), Alignment.CenterVertically) {
                    BotFace(helper.shape, colors.named(helper.color), size = 36.dp)
                    Column(Modifier.weight(1f)) {
                        Say(name, weight = FontWeight.SemiBold)
                        Say(detail, size = LetterSizes.s13, color = colors.muted)
                    }
                }
            }
        }
    }
}
