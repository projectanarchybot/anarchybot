// The first screen, in the order of the web on a phone (web/src/home): the bots, what waits for the
// person, what is going on, the day, what got ready, what comes and the box to ask.
package anarchy.app.screens

import anarchy.app.MainActivity
import anarchy.app.graph
import anarchy.app.ui.Button
import anarchy.app.ui.Card
import anarchy.app.ui.IconButton
import anarchy.app.ui.Look
import anarchy.app.ui.RunProgress
import anarchy.app.ui.Say
import anarchy.app.ui.Strip
import anarchy.app.ui.Title
import anarchy.app.ui.WaitingBot
import anarchy.app.ui.atIt
import anarchy.app.ui.comingAt
import anarchy.app.ui.stateInk
import anarchy.app.ui.timeOf
import anarchy.app.ui.whenOf
import anarchy.shared.contract.Agent
import anarchy.shared.contract.Commands
import anarchy.shared.contract.Item
import anarchy.shared.generated.Art
import anarchy.shared.generated.Icons
import anarchy.shared.generated.LetterSize
import anarchy.shared.generated.LetterSizes
import anarchy.shared.generated.Palette
import anarchy.shared.look.BotFace
import anarchy.shared.look.Icon
import anarchy.shared.look.LocalColors
import anarchy.shared.look.LocalWords
import anarchy.shared.look.named
import anarchy.shared.state.Questions
import anarchy.shared.state.TeamState
import anarchy.shared.state.newId
import anarchy.shared.state.stateOf
import anarchy.shared.things.amountIn
import android.content.ClipData
import android.content.ClipboardManager
import android.text.format.DateUtils
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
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
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.longOrNull
import java.time.LocalDate
import java.time.LocalDateTime

/** The greeting of a phone, which web/src/home/HomePage.svelte writes apart from the sizes. */
private val GREETING = LetterSize(24f, 30f)

private val BUSY = setOf("waiting", "working", "thinking")

/** How a Pix code to be pasted begins. */
private const val PIX = "000201"

@Composable
fun HomeScreen(
    activity: MainActivity,
    state: TeamState,
    way: Way,
) {
    val w = LocalWords.current
    val colors = LocalColors.current
    val workspace = state.workspace
    val now = System.currentTimeMillis()
    val requests = workspace?.requests.orEmpty()
    val hidden = state.arranged.hidden
    val bots = state.bots.filter { it.id !in hidden || state.stateOf(it.id, now) == "waiting" }
    val main = bots.firstOrNull()
    var draft by rememberSaveable { mutableStateOf("") }

    // Anything that happens may have changed it, and so may midnight.
    val today = LocalDate.now().toString()
    LaunchedEffect(workspace, today) {
        activity.graph.tell {
            askHome()
            read(Questions.today(today))
        }
    }
    // A meal of the menu is no thing to do today.
    val things = remember(state.read["today"], state.writes) { state.things("today") }
    val due = things.filter { it.kind != "meal" && it.day == today && it.doneAt == null }
    val home = state.home
    val answered = state.writes.any { it.command.type == "keepRoutines" }
    val away = home?.away?.takeIf { main != null && !state.watches && !answered }
    val busy = bots.filter { state.stateOf(it.id, now) in BUSY }
    // The main bot waits too while its question about the routines has no answer.
    val asksAway = away != null && state.stateOf(main!!.id, now) != "waiting"
    val waiting = busy.count { state.stateOf(it.id, now) == "waiting" } + if (asksAway) 1 else 0
    val working = busy.count { state.stateOf(it.id, now) != "waiting" && !(asksAway && it.id == main.id) }
    val going = workspace?.runs.orEmpty().filter { it.state == "running" }
    // Who works on a flow shown whole does not get a card of its own as well.
    val inFlows = going.mapNotNull { it.steps.getOrNull(it.step)?.agentId }.toSet()
    val apart = busy.filter { it.id !in inFlows || state.stateOf(it.id, now) == "waiting" }
    val quiet = busy.isEmpty() && requests.isEmpty() && going.isEmpty() && away == null
    // With nobody to talk to, the shortcut is forgotten instead of listening some other time.
    LaunchedEffect(activity.talking, workspace != null) {
        if (workspace != null && (main == null || state.watches)) activity.talking = false
    }

    OverScene(activity, state) {
        Column(Modifier.fillMaxWidth()) {
            LazyColumn(Modifier.weight(1f).padding(horizontal = 16.dp).testTag("home"), verticalArrangement = Arrangement.spacedBy(14.dp)) {
                item {
                    Row(Modifier.padding(top = 12.dp), Arrangement.spacedBy(14.dp), Alignment.CenterVertically) {
                        if (main != null) BotFace(main.shape, colors.named(main.color), size = 60.dp, state = state.stateOf(main.id, now))
                        Column {
                            Title(w.homePage_greeting(LocalDateTime.now().hour, state.myName), size = GREETING)
                            Say(
                                // On a phone the requests are on screen right below, so only they are said.
                                w.homePage_summary(if (waiting > 0) 0 else working, waiting),
                                if (requests.isEmpty()) Modifier else Modifier.clickable(role = Role.Button) { way.go(Place.Requests) },
                                color = colors.muted,
                            )
                        }
                    }
                }
                item { Line(state) { activity.graph.tell { retryNow() } } }
                if (workspace != null && bots.isEmpty()) item { NoBot(way) }
                if (bots.size > 1) {
                    item {
                        val others = bots.drop(1).sortedByDescending { state.stateOf(it.id, now) == "waiting" }
                        Row(Modifier.horizontalScroll(rememberScrollState()), Arrangement.spacedBy(8.dp)) {
                            others.forEach { bot -> Small(state, bot, now) { way.go(Place.Chat(null, listOf(bot.id))) } }
                        }
                    }
                }
                if (main != null && quiet && !state.watches) {
                    item {
                        val drawings = listOf(Icons.plane, Icons.mail, Icons.receipt)
                        Row(Modifier.horizontalScroll(rememberScrollState()), Arrangement.spacedBy(8.dp)) {
                            w.homePage_suggestions.forEachIndexed { at, one ->
                                Suggestion(drawings.getOrElse(at) { Icons.sparkle }, one) { draft = one }
                            }
                        }
                    }
                }
                if (away != null) {
                    item(key = "away") {
                        Card(edge = if (requests.isEmpty()) colors.orange else colors.line) {
                            WaitingBot(main!!) {
                                Say(w.homePage_away_title, size = LetterSizes.s16, weight = FontWeight.SemiBold)
                                Say(w.homePage_away_since(away.days), size = LetterSizes.s13, color = colors.orangeInk)
                            }
                            val inDays = ((away.pausesAt - now + DateUtils.DAY_IN_MILLIS / 2) / DateUtils.DAY_IN_MILLIS).toInt()
                            Say(w.homePage_away_text(away.routines, inDays))
                            Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(8.dp)) {
                                Button(
                                    w.homePage_away_pause,
                                    { activity.graph.tell { write(Commands.keepRoutines(false)) } },
                                    Modifier.weight(1f),
                                )
                                Button(
                                    w.homePage_away_keep,
                                    { activity.graph.tell { write(Commands.keepRoutines(true)) } },
                                    Modifier.weight(1f),
                                    Look.Strong,
                                )
                            }
                        }
                    }
                }
                requestCards(activity, state, way)
                items(going, key = { "run-${it.id}" }) { run ->
                    Card(radius = 22.dp) {
                        Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(8.dp), Alignment.CenterVertically) {
                            Title(run.name, Modifier.weight(1f), LetterSizes.s16)
                            IconButton(Icons.chevronRight, w.homePage_open, { way.go(Place.Chat(run.conversationId)) }, size = 44.dp)
                        }
                        Strip(state, run)
                    }
                }
                items(apart, key = { "work-${it.id}" }) { bot -> Work(state, bot, now) { way.go(Place.Chat(it)) } }
                if (due.isNotEmpty()) {
                    item(key = "today") {
                        Column(Modifier.fillMaxWidth(), Arrangement.spacedBy(4.dp)) {
                            Title(w.homePage_today, size = LetterSizes.s16)
                            due.forEach { Due(it) }
                        }
                    }
                }
                val ready = home?.ready.orEmpty()
                if (ready.isNotEmpty()) {
                    item(key = "ready") {
                        Card(radius = 24.dp) {
                            Title(w.homePage_ready, size = LetterSizes.s16)
                            ready.forEach { one ->
                                val agent = state.agent(one.agentId)
                                Passed({
                                    if (one.files) {
                                        Icon(Icons.fileText, colors.yellow, size = 40.dp)
                                    } else {
                                        BotFace(agent.shape, colors.named(agent.color), size = 40.dp)
                                    }
                                }, one.title, "${agent.name}, ${whenOf(one.at)}") { way.go(Place.Chat(one.conversationId)) }
                            }
                        }
                    }
                }
                val coming = home?.coming.orEmpty()
                if (coming.isNotEmpty()) {
                    item(key = "coming") {
                        Card(radius = 24.dp) {
                            Title(w.homePage_coming, size = LetterSizes.s16)
                            coming.forEach { one ->
                                val agent = state.agent(one.agentId)
                                val at = if (DateUtils.isToday(one.at)) whenOf(one.at) else comingAt(one.at)
                                Passed({ BotFace(agent.shape, colors.named(agent.color), size = 32.dp) }, one.name, at, null)
                            }
                        }
                    }
                }
                if (quiet && bots.isNotEmpty()) {
                    item(key = "can") {
                        Column(Modifier.fillMaxWidth(), Arrangement.spacedBy(4.dp)) {
                            Title(w.homePage_canDo, size = LetterSizes.s16)
                            bots.forEach { bot ->
                                Passed(
                                    { BotFace(bot.shape, colors.named(bot.color), size = 40.dp) },
                                    bot.name,
                                    bot.role,
                                ) { way.go(Place.Chat(null, listOf(bot.id))) }
                            }
                        }
                    }
                }
            }
            if (main != null && !state.watches) {
                Column(Modifier.padding(horizontal = 16.dp, vertical = 4.dp)) {
                    Talk(
                        activity,
                        state,
                        null,
                        { draft = dictated(draft, it) },
                        { conversationId, messageId, text ->
                            activity.graph.tell { create(listOf(main.id), text, conversationId, id = messageId) }
                            way.go(Place.Chat(conversationId))
                        },
                    ) { mic ->
                        AskBox(
                            draft,
                            { draft = it },
                            // Files are attached where a conversation begins, which keeps what was written here.
                            plus =
                                w.newConversation to {
                                    way.go(Place.New(draft))
                                    draft = ""
                                },
                            mic = mic,
                        ) {
                            val text = draft.trim()
                            draft = ""
                            val id = newId()
                            activity.graph.tell { create(listOf(main.id), text, id) }
                            way.go(Place.Chat(id))
                        }
                    }
                }
            }
            Tabs(way, requests.size)
        }
    }
}

/** Another bot of the person, in the row under the greeting. */
@Composable
private fun Small(
    state: TeamState,
    bot: Agent,
    now: Long,
    open: () -> Unit,
) {
    val colors = LocalColors.current
    Column(
        Modifier
            .width(68.dp)
            .clip(RoundedCornerShape(14.dp))
            .clickable(role = Role.Button, onClick = open)
            .padding(vertical = 4.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        BotFace(bot.shape, colors.named(bot.color), size = 52.dp, state = state.stateOf(bot.id, now))
        Say(bot.name, size = LetterSizes.s13, align = TextAlign.Center, lines = 1)
    }
}

@Composable
internal fun Suggestion(
    art: Art,
    text: String,
    choose: () -> Unit,
) {
    val colors = LocalColors.current
    Row(
        Modifier
            .heightIn(min = 44.dp)
            .clip(CircleShape)
            .background(colors.panel)
            .border(1.dp, colors.line, CircleShape)
            .clickable(role = Role.Button, onClick = choose)
            .padding(horizontal = 16.dp),
        Arrangement.spacedBy(8.dp),
        Alignment.CenterVertically,
    ) {
        Icon(art, colors.muted, size = 16.dp)
        Say(text, weight = FontWeight.Medium)
    }
}

/** A bot that works, or waits for the person. */
@Composable
private fun Work(
    state: TeamState,
    bot: Agent,
    now: Long,
    open: (String) -> Unit,
) {
    val w = LocalWords.current
    val colors = LocalColors.current
    val workspace = state.workspace ?: return
    val doing = state.stateOf(bot.id, now)
    val conversationId =
        workspace.requests.find { it.agentId == bot.id }?.conversationId
            ?: workspace.live.find { it.activity.agentId == bot.id }?.conversationId
    val title = workspace.conversations.find { it.id == conversationId }?.title
    val run = workspace.runs.find { it.conversationId == conversationId && it.steps.getOrNull(it.step)?.agentId == bot.id }
    val line = state.atIt(w, bot.id).takeIf { doing != "waiting" } ?: w.botState[doing].orEmpty()
    Card(
        if (conversationId == null) Modifier else Modifier.clickable(role = Role.Button) { open(conversationId) },
        radius = 24.dp,
    ) {
        Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(12.dp), Alignment.CenterVertically) {
            BotFace(bot.shape, colors.named(bot.color), size = 48.dp, state = doing)
            Column(Modifier.weight(1f)) {
                Say(title ?: bot.name, weight = FontWeight.SemiBold, lines = 1)
                Say(line, size = LetterSizes.s13, color = colors.stateInk(doing), lines = 1)
            }
        }
        // Only a flow says how much is left.
        if (run != null) RunProgress(run, doing == "waiting")
    }
}

private class Drawn(
    val art: Art,
    val tint: (Palette) -> Color,
)

/** How each kind of thing is drawn in the list of the day. */
private fun drawn(kind: String) =
    when (kind) {
        "appointment" -> Drawn(Icons.mapPin) { it.blue }
        "bill", "subscription" -> Drawn(Icons.receipt) { it.green }
        "contact" -> Drawn(Icons.gift) { it.violet }
        "reminder" -> Drawn(Icons.bell) { it.violet }
        else -> Drawn(Icons.calendarClock) { it.muted }
    }

private fun JsonObject.word(name: String): String? = (get(name) as? JsonPrimitive)?.takeIf { it.isString }?.content

/** The amount and the place of a thing, and the first line of its text. */
private fun about(item: Item): String {
    val amount =
        (item.data["amount"] as? JsonObject)?.let { amount ->
            val cents = (amount["cents"] as? JsonPrimitive)?.longOrNull ?: return@let null
            val currency = amount.word("currency") ?: return@let null
            amountIn(cents, currency)
        }
    return listOfNotNull(amount, item.data.word("where"), item.text.lineSequence().first())
        .filter { it.isNotEmpty() }
        .joinToString(". ")
}

/** Something due today: an appointment, a reminder, a bill and the rest, by the hour. */
@Composable
private fun Due(item: Item) {
    val w = LocalWords.current
    val colors = LocalColors.current
    val context = LocalContext.current
    val look = drawn(item.kind)
    var copied by remember(item.id) { mutableStateOf(false) }
    val code = item.data.word("pay_code")
    val note = about(item)
    Row(
        Modifier.fillMaxWidth().heightIn(min = 56.dp),
        Arrangement.spacedBy(12.dp),
        Alignment.CenterVertically,
    ) {
        Say(item.dueAt?.let { timeOf(it) }.orEmpty(), Modifier.width(48.dp))
        Icon(look.art, look.tint(colors), size = 36.dp)
        Column(Modifier.weight(1f)) {
            Say(if (item.kind == "bill") w.homePage_due(item.title) else item.title, weight = FontWeight.SemiBold, lines = 2)
            if (note.isNotEmpty()) Say(note, size = LetterSizes.s13, color = colors.muted, lines = 1)
        }
        if (code != null) {
            val label =
                if (copied) {
                    w.copied
                } else if (code.startsWith(PIX)) {
                    w.homePage_copyPix
                } else {
                    w.homePage_copyCode
                }
            Button(label, {
                context.getSystemService(ClipboardManager::class.java).setPrimaryClip(ClipData.newPlainText(item.title, code))
                copied = true
            }, height = 44.dp)
        }
    }
}

/** A line of something that got ready, is coming or a bot can do. */
@Composable
private fun Passed(
    lead: @Composable () -> Unit,
    title: String,
    under: String,
    open: (() -> Unit)?,
) {
    Row(
        Modifier
            .fillMaxWidth()
            .heightIn(min = 56.dp)
            .clip(RoundedCornerShape(14.dp))
            .then(if (open == null) Modifier else Modifier.clickable(role = Role.Button, onClick = open)),
        Arrangement.spacedBy(12.dp),
        Alignment.CenterVertically,
    ) {
        lead()
        Column(Modifier.weight(1f)) {
            Say(title, weight = FontWeight.SemiBold, lines = 2)
            if (under.isNotEmpty()) Say(under, size = LetterSizes.s13, color = LocalColors.current.muted, lines = 1)
        }
    }
}
