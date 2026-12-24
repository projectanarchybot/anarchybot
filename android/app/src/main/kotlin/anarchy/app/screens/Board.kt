// The board on a phone: one column at a time, the cards, and what each may do (web/src/board).
package anarchy.app.screens

import anarchy.app.MainActivity
import anarchy.app.graph
import anarchy.app.ui.Button
import anarchy.app.ui.Card
import anarchy.app.ui.Choice
import anarchy.app.ui.Confirm
import anarchy.app.ui.IconButton
import anarchy.app.ui.Look
import anarchy.app.ui.Menu
import anarchy.app.ui.Say
import anarchy.app.ui.Segments
import anarchy.app.ui.Title
import anarchy.app.ui.dayFor
import anarchy.app.ui.doing
import anarchy.app.ui.finishedAt
import anarchy.app.ui.request
import anarchy.app.ui.stateInk
import anarchy.app.ui.stopwatch
import anarchy.shared.contract.Command
import anarchy.shared.contract.Commands
import anarchy.shared.contract.Item
import anarchy.shared.contract.STAGES
import anarchy.shared.generated.Icons
import anarchy.shared.generated.LetterSizes
import anarchy.shared.generated.Palette
import anarchy.shared.look.BotFace
import anarchy.shared.look.Icon
import anarchy.shared.look.LocalColors
import anarchy.shared.look.LocalWords
import anarchy.shared.look.named
import anarchy.shared.state.Questions
import anarchy.shared.state.TeamState
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.delay
import kotlinx.serialization.builtins.ListSerializer
import kotlinx.serialization.builtins.serializer
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import java.time.DayOfWeek
import java.time.LocalDate
import java.time.ZoneId
import java.time.temporal.TemporalAdjusters

/** What a bot is shown doing on the card of a column. */
private val FACES = mapOf("todo" to "resting", "doing" to "working", "waiting" to "waiting", "done" to "done")

/** A bot is on it: taking it out of there stops the bot (board/board.ts). */
private val Item.withBot get() = stage == "doing" || stage == "waiting"

/** The start of the week, a Monday: what was done before it leaves the board. */
private fun startOfWeek(): Long =
    LocalDate
        .now()
        .with(TemporalAdjusters.previousOrSame(DayOfWeek.MONDAY))
        .atStartOfDay(ZoneId.systemDefault())
        .toInstant()
        .toEpochMilli()

/** The cards that wait for one another, the next first, with what was just asked of it. */
private fun TeamState.line(): List<String> {
    val asked =
        writes
            .lastOrNull { it.command.type == "lineUp" }
            ?.command
            ?.fields
            ?.get("ids") as? JsonArray
    return asked?.mapNotNull { (it as? JsonPrimitive)?.content }
        ?: readAs("boardLine", ListSerializer(String.serializer())).orEmpty()
}

/** What the person is asked before a card goes on. */
private class Picking(
    val id: String,
    val start: Boolean,
)

@Composable
fun BoardScreen(
    activity: MainActivity,
    state: TeamState,
    way: Way,
) {
    val w = LocalWords.current
    val colors = LocalColors.current
    val participates = !state.watches

    LaunchedEffect(state.workspace?.itemsRev) {
        val week = startOfWeek()
        activity.graph.tell {
            STAGES.forEach { read(Questions.cards(it, week.takeIf { _ -> it == "done" })) }
            read(Questions.line)
        }
    }
    val names = STAGES.map { "cards:$it" }
    val cards = remember(state.read, state.writes) { state.things(*names.toTypedArray()) }
    val line = state.line()
    val columns = STAGES.associateWith { stage -> cards.filter { it.stage == stage } }
    var chosen by rememberSaveable { mutableStateOf<String?>(null) }
    val stage = chosen ?: if (columns.getValue("waiting").isNotEmpty()) "waiting" else "todo"

    // Empty for a new task, which an example may begin.
    var editing by rememberSaveable { mutableStateOf<String?>(null) }
    var example by rememberSaveable { mutableStateOf("") }
    var menu by remember { mutableStateOf<String?>(null) }
    var removing by remember { mutableStateOf<String?>(null) }
    var picking by remember { mutableStateOf<Picking?>(null) }
    var repeats by remember { mutableStateOf(false) }

    fun send(vararg commands: Command) = activity.graph.tell { commands.forEach { write(it) } }

    fun start(item: Item) {
        repeats = item.repeat != null
        if (repeats) return
        if (item.agentId == null) picking = Picking(item.id, start = true) else send(Commands.startItem(item.id))
    }

    Column(Modifier.fillMaxWidth()) {
        Row(
            Modifier.fillMaxWidth().padding(start = 16.dp, end = 16.dp, top = 12.dp, bottom = 10.dp),
            Arrangement.spacedBy(8.dp),
            Alignment.CenterVertically,
        ) {
            Title(w.apps["quadro"].orEmpty(), Modifier.weight(1f))
            // Whoever only reads adds nothing.
            if (participates) {
                IconButton(
                    Icons.plus,
                    w.board_add,
                    { editing = "" },
                    Modifier.testTag("addTask"),
                    size = 44.dp,
                    fill = colors.strong,
                    ink = colors.onStrong,
                )
            }
        }
        Column(Modifier.fillMaxWidth().padding(horizontal = 16.dp), Arrangement.spacedBy(14.dp)) {
            Line(state) { activity.graph.tell { retryNow() } }
            Failure(if (repeats) w.board_repeats else state.denied?.let { w.refusal[it] ?: it }.orEmpty())
            Row(
                Modifier.fillMaxWidth().selectableGroup().semantics { contentDescription = w.board_columnsName },
                Arrangement.spacedBy(6.dp),
            ) {
                STAGES.forEach { one ->
                    Column(
                        Modifier
                            .weight(1f)
                            .heightIn(min = 56.dp)
                            .column(colors, one, one == stage)
                            .selectable(one == stage, role = Role.Tab) { chosen = one }
                            .testTag("column-$one"),
                        Arrangement.Center,
                        Alignment.CenterHorizontally,
                    ) {
                        val tone = if (one == stage) colors.columnInk(one) else colors.ink
                        Say(columns.getValue(one).size.toString(), size = LetterSizes.s18, color = tone, weight = FontWeight.SemiBold)
                        Say(
                            w.board_short[one].orEmpty(),
                            size = LetterSizes.s12,
                            color = if (one == stage) tone else colors.muted,
                            weight = FontWeight.Medium,
                            lines = 1,
                            fitted = true,
                        )
                    }
                }
            }
            Say(w.board_hints[stage].orEmpty(), color = colors.muted)
        }
        LazyColumn(
            Modifier
                .fillMaxWidth()
                .weight(1f)
                .padding(horizontal = 16.dp)
                .testTag("board"),
            verticalArrangement = Arrangement.spacedBy(14.dp),
        ) {
            items(columns.getValue(stage), key = { it.id }) { item ->
                BoardCard(
                    activity,
                    state,
                    way,
                    item,
                    line.indexOf(item.id),
                    press =
                        if (participates) {
                            { menu = item.id }
                        } else {
                            item.conversationId?.let { id -> { way.go(Place.Chat(id)) } }
                        },
                    pick = { picking = Picking(item.id, start = false) },
                )
            }
            // A board with nothing at all shows how to begin, once it is known that it has nothing.
            val empty = names.all { it in state.read } && cards.isEmpty()
            if (empty && participates && stage == "todo") {
                if (state.bots.isEmpty()) item { NoBot(way) }
                items(w.board_examples, key = { it }) { title ->
                    Card(radius = 20.dp) {
                        Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(12.dp), Alignment.CenterVertically) {
                            Say(title, Modifier.weight(1f), weight = FontWeight.Medium)
                            Button(
                                w.use,
                                {
                                    example = title
                                    editing = ""
                                },
                                Modifier.semantics { contentDescription = w.useNamed(title) },
                                height = 40.dp,
                            )
                        }
                    }
                }
            }
        }
        Tabs(
            way,
            state.workspace
                ?.requests
                .orEmpty()
                .size,
        )
    }

    val open = cards.find { it.id == editing }
    if (participates && (editing == "" || open != null)) {
        TaskSheet(activity, state, open, example) {
            editing = null
            example = ""
        }
    }
    val asked = picking
    val picked = cards.find { it.id == asked?.id }
    if (asked != null && picked != null) {
        PickSheet(state, if (asked.start) w.board_start else w.board_choose, { picking = null }) { bot ->
            val given =
                Commands.saveItem(
                    buildJsonObject {
                        put("id", picked.id)
                        put("agent", bot.name)
                        put("version", picked.version)
                    },
                )
            if (asked.start) send(given, Commands.startItem(picked.id)) else send(given)
        }
    }
    cards.find { it.id == menu }?.let { item ->
        val column = columns.getValue(item.stage ?: "todo")
        val at = column.indexOfFirst { it.id == item.id }
        val projectId = state.workspace?.project?.id
        val place = line.indexOf(item.id)

        fun move(
            to: String,
            before: String? = null,
        ) = send(Commands.moveItem(item.id, to, before))

        fun lineUp(ids: List<String>) {
            if (projectId != null) send(Commands.lineUp(projectId, ids))
        }
        val choices =
            listOfNotNull(
                Choice(w.board_start) { start(item) }.takeUnless { item.withBot },
                Choice(w.board_stopBack) { move("todo") }.takeIf { item.withBot },
                Choice(if (item.withBot) w.board_stopFinish else w.board_finish) { move("done") }
                    .takeIf { item.stage != "done" },
                Choice(w.board_back) { move("todo") }.takeIf { item.stage == "done" },
                // One place up or down: ahead of the one above, or of the one after the next.
                Choice(w.board_up) { move(item.stage ?: "todo", column[at - 1].id) }.takeIf { at > 0 },
                Choice(w.board_down) { move(item.stage ?: "todo", column.getOrNull(at + 2)?.id) }
                    .takeIf { at < column.lastIndex },
                Choice(w.board_pick) {
                    repeats = item.repeat != null
                    if (!repeats) picking = Picking(item.id, start = false)
                }.takeUnless { item.withBot },
                Choice(w.teamCare_unline) { lineUp(line - item.id) }.takeIf { place >= 0 },
                Choice(w.teamCare_line) { lineUp(line + item.id) }
                    .takeIf { place < 0 && item.stage == "todo" && item.agentId != null && item.repeat == null },
                item.conversationId?.let { id -> Choice(w.board_open) { way.go(Place.Chat(id)) } },
                Choice(w.board_change) { editing = item.id },
                // A card a bot is on is stopped first.
                Choice(w.board_remove, danger = true) { removing = item.id }.takeUnless { item.withBot },
            )
        Menu(item.title, choices, { menu = null })
    }
    cards.find { it.id == removing }?.let { item ->
        Confirm(
            Icons.trash,
            w.form_removeTitle(item.title),
            w.board_removeText,
            w.form_removeConfirm(item.title),
            { send(Commands.removeItem(item.id)) },
            { removing = null },
        )
    }
}

private fun Palette.columnInk(stage: String): Color =
    when (stage) {
        "doing" -> greenInk
        "waiting" -> orangeInk
        "done" -> blueInk
        else -> ink
    }

/** The counter of a column, marked while its cards are on screen (board/look.ts). */
private fun Modifier.column(
    colors: Palette,
    stage: String,
    chosen: Boolean,
): Modifier {
    val shape = RoundedCornerShape(18.dp)
    val (edge, fill) =
        when {
            !chosen -> colors.line to colors.panel
            stage == "doing" -> colors.green to colors.greenSoft
            stage == "waiting" -> colors.orange to colors.orangeSoft
            stage == "done" -> colors.blue to colors.blueSoft
            else -> colors.outline to colors.field
        }
    return clip(shape).background(fill).border(if (chosen) 1.5.dp else 1.dp, edge, shape)
}

@Composable
private fun BoardCard(
    activity: MainActivity,
    state: TeamState,
    way: Way,
    item: Item,
    /** Where it waits among those that begin one after the other; -1 outside them. */
    place: Int,
    press: (() -> Unit)?,
    pick: () -> Unit,
) {
    val w = LocalWords.current
    val colors = LocalColors.current
    val stage = item.stage ?: "todo"
    val face = FACES[stage] ?: "resting"
    val agent = item.agentId?.let(state::agent)
    val activityNow =
        state.workspace
            ?.live
            ?.find { it.conversationId == item.conversationId && it.activity.agentId == item.agentId }
            ?.activity
    val request =
        state.workspace
            ?.requests
            ?.find { it.conversationId == item.conversationId }
            .takeIf { stage == "waiting" }
    val shape = RoundedCornerShape(22.dp)
    Card(
        if (press == null) Modifier else Modifier.clip(shape).clickable(role = Role.Button, onClick = press),
        edge = if (stage == "waiting") colors.orange else colors.line,
    ) {
        Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(12.dp), Alignment.CenterVertically) {
            if (agent != null) {
                BotFace(agent.shape, colors.named(agent.color), size = 44.dp, state = face)
            } else {
                Box(Modifier.size(44.dp).border(1.dp, colors.outline, CircleShape), Alignment.Center) {
                    Icon(Icons.plus, colors.muted, size = 16.dp)
                }
            }
            Column(Modifier.weight(1f)) {
                Say(item.title, size = LetterSizes.s16, weight = FontWeight.SemiBold, lines = 1)
                val sub =
                    when {
                        stage == "todo" && place == 1 -> w.teamCare_next
                        stage == "todo" && place >= 0 -> w.teamCare_inLine(place + 1)
                        stage == "doing" ->
                            activityNow?.takeIf { it.state == "working" }?.step?.let(w::doing) ?: item.text
                        stage == "waiting" ->
                            request?.approval?.let { it.reason ?: w.request(it.kind) } ?: item.text
                        else -> ""
                    }
                val under = sub.ifEmpty { agent?.name.orEmpty() }
                when {
                    under.isNotEmpty() -> Say(under, size = LetterSizes.s13, color = colors.stateInk(face), lines = 1)
                    press != null && !state.watches && !item.withBot ->
                        Say(
                            w.board_pick,
                            Modifier.clickable(role = Role.Button, onClick = pick).heightIn(min = 32.dp),
                            LetterSizes.s13,
                            colors.muted,
                        )
                    else -> Say(w.board_nobody, size = LetterSizes.s13, color = colors.muted)
                }
            }
            val time =
                when {
                    stage == "done" -> item.doneAt?.let { finishedAt(it) }
                    stage == "todo" -> item.day?.let(w::dayFor)
                    stage == "doing" && activityNow?.state == "working" -> activityNow.since?.let { since(it) }
                    else -> null
                }
            if (time != null) Say(time, size = LetterSizes.s13, color = colors.muted)
        }
        item.progress?.let { done -> Segments(List(done.total) { it < done.done }, colors.green) }
        if (request != null && !state.watches) {
            Column(Modifier.semantics { liveRegion = LiveRegionMode.Polite }, Arrangement.spacedBy(8.dp)) {
                Answers(activity, state, request.conversationId, request.approval, { way.go(Place.Chat(request.conversationId)) })
            }
        }
    }
}

/** The time since `from`, counted while it is on screen. */
@Composable
private fun since(from: Long): String {
    var now by remember { mutableLongStateOf(System.currentTimeMillis()) }
    LaunchedEffect(Unit) {
        while (true) {
            delay(SECOND_MS)
            now = System.currentTimeMillis()
        }
    }
    return stopwatch(now - from)
}

/** Where a bot is needed and there is none: every one of them is made by the person. */
@Composable
fun NoBot(way: Way) {
    val w = LocalWords.current
    Card {
        Say(w.noBot_title, size = LetterSizes.s18, weight = FontWeight.SemiBold)
        Say(w.noBot_note, size = LetterSizes.s14, color = LocalColors.current.muted)
        Button(w.createBot, { way.go(Place.NewBot) }, Modifier.fillMaxWidth().testTag("newBot"), Look.Strong)
    }
}
