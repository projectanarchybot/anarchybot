// A meeting going on: its agenda, what was put on the screen, what was agreed, who is around the
// table and what only the person can settle. As web/src/meetings at the width of a phone.
package anarchy.app.screens

import anarchy.app.MainActivity
import anarchy.app.graph
import anarchy.app.ui.Button
import anarchy.app.ui.Card
import anarchy.app.ui.IconButton
import anarchy.app.ui.Look
import anarchy.app.ui.Say
import anarchy.app.ui.Title
import anarchy.app.ui.doing
import anarchy.shared.contract.Command
import anarchy.shared.contract.Meeting
import anarchy.shared.contract.MeetingCommands
import anarchy.shared.contract.Point
import anarchy.shared.contract.Shown
import anarchy.shared.contract.Topic
import anarchy.shared.generated.Icons
import anarchy.shared.generated.LetterSizes
import anarchy.shared.generated.Words
import anarchy.shared.look.BotFace
import anarchy.shared.look.Icon
import anarchy.shared.look.LocalColors
import anarchy.shared.look.LocalWords
import anarchy.shared.look.named
import anarchy.shared.state.TeamState
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.Dialog
import kotlinx.serialization.json.jsonPrimitive
import java.time.LocalDate
import java.time.format.DateTimeFormatter
import java.time.format.TextStyle
import java.time.temporal.ChronoUnit
import java.util.Locale

/** Where a meeting stands: "Estoque, 2 de 4", or its title between topics. */
fun Words.placeOf(meeting: Meeting): String {
    val at = meeting.topics.indexOfFirst { it.state == "now" }
    return if (at < 0) meeting.title else meetings_place(meeting.topics[at].title, at + 1, meeting.topics.size)
}

/** The minutes of the agenda that are still to come. */
fun minutesLeft(meeting: Meeting) = meeting.topics.filter { it.state != "done" }.sumOf { it.minutes }

/** A day due, as said after a name: "hoje", "quarta", or the date when far. `day` is `YYYY-MM-DD`. */
fun Words.dueDay(day: String): String {
    val at = runCatching { LocalDate.parse(day) }.getOrNull() ?: return day
    val ahead = ChronoUnit.DAYS.between(LocalDate.now(), at)
    val locale = Locale.forLanguageTag(language)
    return when {
        ahead == 0L -> today
        ahead == 1L -> tomorrow
        ahead == -1L -> yesterday
        ahead in 2..6 -> at.dayOfWeek.getDisplayName(TextStyle.FULL, locale)
        else -> at.format(DateTimeFormatter.ofPattern("d MMM", locale))
    }
}

/** What the person does to a meeting; why not is said where it was asked. */
@Composable
fun rememberMeetingOrder(activity: MainActivity): Pair<String, (Command) -> Unit> {
    val w = LocalWords.current
    var failed by remember { mutableStateOf("") }
    return failed to { command ->
        failed = ""
        activity.graph.tell {
            order(command) { reply -> if (reply.error != null) failed = w.refusal[reply.reason] ?: reply.reason }
        }
    }
}

@Composable
private fun PartTitle(text: String) = Title(text, Modifier.padding(vertical = 4.dp), LetterSizes.s16)

/** What was talked about, what is being now and what comes. */
@Composable
fun Agenda(
    state: TeamState,
    meeting: Meeting,
) {
    Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
        meeting.topics.forEachIndexed { at, topic -> AgendaLine(state, meeting, topic, at + 1) }
    }
}

@Composable
private fun AgendaLine(
    state: TeamState,
    meeting: Meeting,
    topic: Topic,
    number: Int,
) {
    val w = LocalWords.current
    val colors = LocalColors.current
    val owner = topic.agentId?.let { state.agent(it).name } ?: w.meetings_everyone
    val under =
        when (topic.state) {
            "now" -> w.meetings_now(owner)
            "next" -> owner
            else ->
                meeting.points.find { it.kind == "decided" && it.topic == topic.title }?.text
                    ?: "$owner, ${w.meetings_short(topic.minutes)}"
        }
    val now = topic.state == "now"
    Row(
        Modifier
            .fillMaxWidth()
            .heightIn(min = 52.dp)
            .background(if (now) colors.field else Color.Transparent, RoundedCornerShape(16.dp))
            .padding(horizontal = 10.dp)
            .semantics(mergeDescendants = true) {},
        Arrangement.spacedBy(12.dp),
        Alignment.CenterVertically,
    ) {
        if (topic.state == "done") {
            Box(Modifier.size(24.dp).background(colors.green, CircleShape), Alignment.Center) {
                Icon(Icons.check, Color.White, size = 14.dp)
            }
        } else {
            Box(Modifier.size(24.dp).border(1.5.dp, if (now) colors.ink else colors.outline, CircleShape), Alignment.Center) {
                Say(number.toString(), size = LetterSizes.s12, weight = FontWeight.SemiBold)
            }
        }
        Column(Modifier.weight(1f)) {
            Say(
                topic.title,
                color = if (topic.state == "done") colors.muted else colors.ink,
                weight = if (now) FontWeight.SemiBold else FontWeight.Medium,
                lines = 1,
            )
            Say(under, size = LetterSizes.s13, color = colors.muted, lines = 1)
        }
    }
}

/** What was agreed on so far. */
@Composable
fun Agreed(
    state: TeamState,
    meeting: Meeting,
) {
    val w = LocalWords.current
    val colors = LocalColors.current
    val agreed = meeting.points.filter { it.kind != "open" }
    if (agreed.isEmpty()) Say(w.meetings_nothingAgreed, size = LetterSizes.s13, color = colors.muted)
    agreed.forEach { point ->
        Row(
            Modifier.fillMaxWidth().heightIn(min = 56.dp).semantics(mergeDescendants = true) {},
            Arrangement.spacedBy(12.dp),
            Alignment.CenterVertically,
        ) {
            val who = point.agentId?.let(state::agent)
            if (who != null) {
                BotFace(who.shape, colors.named(who.color), size = 36.dp)
            } else {
                Box(Modifier.size(36.dp), Alignment.Center) { Icon(Icons.check, colors.muted, size = 18.dp) }
            }
            Column(Modifier.weight(1f)) {
                Say(point.text, weight = FontWeight.Medium, lines = 2)
                val due = point.due?.let { w.dueDay(it) }
                val under = if (who == null) due.orEmpty() else due?.let { w.meetings_until(who.name, it) } ?: who.name
                Say(under, size = LetterSizes.s13, color = colors.muted, lines = 1)
            }
        }
    }
}

/** The agenda, what was put on the screen and what was agreed, one under the other. */
@Composable
fun MeetingSide(
    state: TeamState,
    meeting: Meeting,
    modifier: Modifier = Modifier,
) {
    val w = LocalWords.current
    Column(modifier.testTag("meetingSide"), Arrangement.spacedBy(12.dp)) {
        Card { Agenda(state, meeting) }
        if (meeting.shown.isNotEmpty()) {
            Card {
                PartTitle(w.meetings_onScreen)
                meeting.shown.filter { it.kind != "button" }.forEach { ShownBlock(it) }
            }
        }
        Card {
            PartTitle(w.meetings_agreed)
            Agreed(state, meeting)
        }
    }
}

/** One thing a bot put on the screen. A table and a chart are lines; a picture is told by its words. */
@Composable
private fun ShownBlock(block: Shown) {
    val colors = LocalColors.current
    block.title?.let { Say(it, weight = FontWeight.SemiBold) }
    if (block.text.isNotEmpty()) Say(block.text)
    block.items.forEach { item ->
        Row(Modifier.fillMaxWidth().semantics(mergeDescendants = true) {}, Arrangement.spacedBy(12.dp), Alignment.CenterVertically) {
            if (block.kind == "checklist") {
                Box(Modifier.size(20.dp).border(2.dp, if (item.done) colors.green else colors.outline, CircleShape), Alignment.Center) {
                    if (item.done) Icon(Icons.check, colors.green, size = 12.dp)
                }
                Say(item.text, Modifier.weight(1f), color = if (item.done) colors.muted else colors.ink)
            } else {
                Say(item.label, Modifier.weight(1f))
                item.note?.let {
                    val ink =
                        when (item.tone) {
                            "good" -> colors.greenInk
                            "attention" -> colors.orangeInk
                            else -> colors.muted
                        }
                    Say(it, size = LetterSizes.s13, color = ink)
                }
                Say(item.value, weight = FontWeight.SemiBold)
            }
        }
    }
    val rows =
        if (block.kind == "chart") {
            block.points.map { point -> point.map { it.jsonPrimitive.content } }
        } else {
            (listOf(block.columns) + block.rows).filter { it.isNotEmpty() }
        }
    rows.forEach { row ->
        Row(Modifier.fillMaxWidth().semantics(mergeDescendants = true) {}, Arrangement.spacedBy(8.dp)) {
            row.forEachIndexed { at, cell ->
                Say(cell, Modifier.weight(1f), align = if (at == 0) TextAlign.Start else TextAlign.End)
            }
        }
    }
    block.alt?.let { Say(it, color = colors.muted) }
}

/** What only the person settles, with the ways a bot offered to answer it. */
@Composable
fun OpenPoint(
    activity: MainActivity,
    state: TeamState,
    conversationId: String,
    point: Point,
) {
    Column(Modifier.fillMaxWidth().testTag("openPoint"), Arrangement.spacedBy(8.dp)) {
        Say(point.text, size = LetterSizes.s18, weight = FontWeight.Medium)
        if (state.participates && point.options.isNotEmpty()) {
            FlowRow(horizontalArrangement = Arrangement.spacedBy(10.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
                point.options.forEachIndexed { at, option ->
                    Button(
                        option,
                        { activity.graph.tell { send(conversationId, "${point.text} $option") } },
                        look = if (at == 0) Look.Strong else Look.Outline,
                    )
                }
            }
        }
    }
}

/** Who takes part besides who speaks, and who wants to. A touch gives the floor, as saying the name does. */
@Composable
fun Round(
    activity: MainActivity,
    state: TeamState,
    conversationId: String,
    meeting: Meeting,
    speaker: String,
) {
    val w = LocalWords.current
    val colors = LocalColors.current
    val others =
        meeting.bots
            .map { it.agentId }
            .filter { it != speaker }
            .map(state::agent)
    val doings = state.conversations[conversationId]?.activities.orEmpty()
    FlowRow(
        Modifier.fillMaxWidth().testTag("round"),
        Arrangement.Center,
        Arrangement.spacedBy(12.dp),
    ) {
        others.forEach { agent ->
            val hand = agent.id in meeting.hands
            val at = doings.find { it.agentId == agent.id }
            val step = at?.takeIf { it.state == "working" }?.step
            val under =
                when {
                    hand -> w.meetings_wantsToSpeak
                    step != null -> w.doing(step)
                    agent.id == meeting.chair -> w.meetings_takesNotes
                    else -> agent.role
                }
            val label = w.meetings_callOn(agent.name)
            Column(
                Modifier
                    .width(74.dp)
                    .clickable(enabled = state.participates, role = Role.Button, onClickLabel = label) {
                        activity.graph.tell { send(conversationId, w.meetings_turnOf(agent.name)) }
                    }.semantics(mergeDescendants = true) { if (hand) stateDescription = w.meetings_wantsToSpeak },
                Arrangement.spacedBy(6.dp),
                Alignment.CenterHorizontally,
            ) {
                Box {
                    BotFace(agent.shape, colors.named(agent.color), size = 48.dp, state = if (hand) "waiting" else "resting")
                    if (hand) {
                        Box(
                            Modifier
                                .align(Alignment.TopEnd)
                                .offset(6.dp, (-6).dp)
                                .size(28.dp)
                                .background(colors.orange, CircleShape),
                            Alignment.Center,
                        ) { Icon(Icons.hand, Color(0xFF101214), size = 16.dp) }
                    }
                }
                Say(agent.name, weight = FontWeight.SemiBold, lines = 1)
                Say(
                    under,
                    size = LetterSizes.s13,
                    color = if (hand) colors.orangeInk else colors.muted,
                    weight = if (hand) FontWeight.Medium else FontWeight.Normal,
                    lines = 1,
                )
            }
        }
    }
}

/** Where a meeting in writing is, under the title of its conversation. */
@Composable
fun MeetingStrip(
    activity: MainActivity,
    state: TeamState,
    meeting: Meeting,
) {
    val w = LocalWords.current
    val colors = LocalColors.current
    var seen by remember { mutableStateOf(false) }
    val (failed, order) = rememberMeetingOrder(activity)
    Column(
        Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 6.dp).testTag("meetingStrip"),
        Arrangement.spacedBy(8.dp),
    ) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Say(w.placeOf(meeting), Modifier.weight(1f), LetterSizes.s13, colors.muted, lines = 1)
            IconButton(Icons.menu, w.meetings_seeAgenda, { seen = true }, size = 44.dp, ring = colors.line)
        }
        if (state.participates) {
            Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(8.dp)) {
                Button(w.meetings_pass, { order(MeetingCommands.pass(meeting.id)) }, Modifier.weight(1f), height = 44.dp)
                Button(w.meetings_finish, { order(MeetingCommands.end(meeting.id)) }, Modifier.weight(1f), Look.Danger, 44.dp)
            }
        }
        Failure(failed)
    }
    if (seen) {
        Sheet(w.meetings_agenda, { seen = false }) {
            Say(w.meetings_left(minutesLeft(meeting)), size = LetterSizes.s13, color = colors.muted)
            Agenda(state, meeting)
            PartTitle(w.meetings_agreed)
            Agreed(state, meeting)
        }
    }
}

/** A part over the screen, closed by the back of the phone, by its button or by a touch outside. */
@Composable
fun Sheet(
    title: String,
    close: () -> Unit,
    content: @Composable () -> Unit,
) {
    Dialog(onDismissRequest = close) {
        Card(Modifier.testTag("sheet"), radius = 28.dp, padding = 20.dp) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Title(title, Modifier.weight(1f), LetterSizes.s18)
                IconButton(Icons.x, LocalWords.current.close, close, size = 44.dp, drawn = 16.dp)
            }
            Column(Modifier.weight(1f, fill = false).verticalScroll(rememberScrollState()), Arrangement.spacedBy(12.dp)) {
                content()
            }
        }
    }
}
