// Where the meeting of a group is marked: what is talked about, when, and who takes part. As
// web/src/meetings/PlanPage.svelte at the width of a phone.
package anarchy.app.screens

import anarchy.app.MainActivity
import anarchy.app.call.From
import anarchy.app.graph
import anarchy.app.ui.Button
import anarchy.app.ui.Card
import anarchy.app.ui.Field
import anarchy.app.ui.Header
import anarchy.app.ui.IconButton
import anarchy.app.ui.Look
import anarchy.app.ui.Say
import anarchy.app.ui.Segmented
import anarchy.app.ui.Switch
import anarchy.app.ui.Title
import anarchy.shared.contract.Agent
import anarchy.shared.contract.Meeting
import anarchy.shared.contract.MeetingCommands
import anarchy.shared.contract.MeetingEdit
import anarchy.shared.contract.TopicEdit
import anarchy.shared.generated.Icons
import anarchy.shared.generated.LetterSizes
import anarchy.shared.look.BotFace
import anarchy.shared.look.Icon
import anarchy.shared.look.LocalColors
import anarchy.shared.look.LocalWords
import anarchy.shared.look.named
import anarchy.shared.state.TeamState
import android.app.TimePickerDialog
import android.text.format.DateFormat
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import java.time.DayOfWeek
import java.time.ZoneId
import java.time.format.TextStyle
import java.util.Locale

private val EVERY = listOf("once", "week", "day")
private val LIMITS = listOf(6, 10, 15, 20, 30, 40)
private const val MOST_TOPICS = 20
private const val MOST_MINUTES = 120
private const val USUAL_MINUTES = 3
private const val USUAL_HOUR = "09:00"

private fun editOf(meeting: Meeting) =
    MeetingEdit(
        bots = meeting.bots.map { it.agentId },
        topics = meeting.topics.map { TopicEdit(it.id, it.title, it.agentId, it.minutes) },
        toBoard = meeting.toBoard,
        every = meeting.every,
        weekday = meeting.weekday,
        at = meeting.at,
        turnLimit = meeting.turnLimit,
    )

private fun <T> List<T>.moved(
    from: Int,
    to: Int,
) = toMutableList().apply { add(to, removeAt(from)) }

@Composable
fun MeetingScreen(
    activity: MainActivity,
    state: TeamState,
    way: Way,
    conversationId: String,
) {
    val w = LocalWords.current
    val colors = LocalColors.current
    val graph = activity.graph
    val conversation = state.conversations[conversationId]
    val planned = conversation?.meetings?.find { it.state == "planned" }
    val going = conversation?.meetings?.any { it.state == "going" } == true
    val call = rememberCaller(activity) { way.go(Place.Call(it)) }
    var failed by remember { mutableStateOf("") }

    DisposableEffect(conversationId) {
        graph.tell {
            open(conversationId)
            watching(conversationId)
        }
        onDispose { graph.tell { watching(null) } }
    }
    // The meeting is marked when the page is first opened. One that goes on is followed in the conversation.
    LaunchedEffect(going, planned == null) {
        if (going) {
            way.toChat(conversationId)
        } else if (planned == null && !state.watches) {
            graph.tell {
                ask(MeetingCommands.plan(conversationId, ZoneId.systemDefault().id)) { reply ->
                    if (reply.error != null) failed = w.refusal[reply.reason] ?: reply.reason
                }
            }
        }
    }

    // What is on screen: what the person changed, until the server says how it stands.
    val told = remember(planned) { planned?.let(::editOf) }
    val sent = rememberSent(told)

    fun change(next: MeetingEdit) {
        val id = planned?.id ?: return
        failed = ""
        val answered = sent.going(next, { failed = it }) {}
        graph.tell {
            ask(MeetingCommands.save(id, next)) { reply ->
                answered(reply.error?.let { w.refusal[reply.reason] ?: reply.reason })
            }
        }
    }

    // The bots of the group, the one that conducts first.
    val members =
        conversation
            ?.agentIds
            .orEmpty()
            .map(state::agent)
            .filterNot { it.removed }
            .sortedByDescending { it.id == planned?.chair }

    fun begin() {
        val meeting = planned ?: return
        // By voice where calls can be made, in writing otherwise.
        if (state.workspace?.calls == true) {
            call(conversationId, meeting.chair, From.New)
        } else {
            graph.tell {
                ask(MeetingCommands.start(meeting.id)) { reply ->
                    if (reply.error != null) {
                        failed = w.refusal[reply.reason] ?: reply.reason
                    } else {
                        // One in writing may be over before it is seen going on.
                        activity.runOnUiThread { if (way.here == Place.Meeting(conversationId)) way.toChat(conversationId) }
                    }
                }
            }
        }
    }

    Column(Modifier.fillMaxWidth()) {
        Header(planned?.title.orEmpty(), way::back) {
            if (!state.watches && planned != null) {
                IconButton(
                    Icons.phone,
                    w.meetings_begin,
                    ::begin,
                    Modifier.testTag("begin"),
                    size = 44.dp,
                    drawn = 16.dp,
                    fill = colors.strong,
                    ink = colors.onStrong,
                )
            }
        }
        Failure(failed)
        val shown = sent.value(told)
        if (planned == null || shown == null) return@Column
        var opened by rememberSaveable(planned.id) { mutableStateOf<Int?>(null) }
        Column(
            Modifier
                .fillMaxWidth()
                .verticalScroll(rememberScrollState())
                .padding(16.dp)
                .testTag("plan"),
            Arrangement.spacedBy(16.dp),
        ) {
            PlanAgenda(state, planned, shown, members.find { it.id == planned.chair }) { opened = it }
            When(shown, !state.watches, ::change)
            Seats(!state.watches, planned, shown, members, ::change)
            Card(radius = 20.dp, padding = 18.dp) {
                Title(w.meetings_after, size = LetterSizes.s16)
                Switch(
                    w.meetings_toBoard,
                    shown.toBoard,
                    enabled = !state.watches,
                    content = { Lines(w.meetings_toBoard, w.meetings_onlyConfirmed) },
                ) { change(shown.copy(toBoard = it)) }
            }
        }
        opened?.let { at ->
            val topic = shown.topics.getOrNull(at)
            val seated = members.filter { it.id in shown.bots }

            fun move(to: Int) {
                change(shown.copy(topics = shown.topics.moved(at, to)))
                opened = to
            }
            TopicSheet(
                topic,
                seated,
                save = { saved ->
                    val topics = if (topic == null) shown.topics + saved else shown.topics.toMutableList().apply { set(at, saved) }
                    change(shown.copy(topics = topics))
                    opened = null
                },
                remove =
                    if (topic != null && shown.topics.size > 1) {
                        {
                            change(shown.copy(topics = shown.topics - topic))
                            opened = null
                        }
                    } else {
                        null
                    },
                up = if (topic != null && at > 0) ({ move(at - 1) }) else null,
                down = if (topic != null && at < shown.topics.lastIndex) ({ move(at + 1) }) else null,
                close = { opened = null },
            )
        }
    }
}

/** A name with what is said of it under it, beside a switch. */
@Composable
private fun Lines(
    name: String,
    help: String,
) {
    Column {
        Say(name, weight = FontWeight.Medium)
        Say(help, size = LetterSizes.s13, color = LocalColors.current.muted)
    }
}

@Composable
private fun PlanAgenda(
    state: TeamState,
    planned: Meeting,
    edit: MeetingEdit,
    chair: Agent?,
    open: (Int) -> Unit,
) {
    val w = LocalWords.current
    val colors = LocalColors.current
    Card(radius = 20.dp, padding = 18.dp) {
        Title(w.meetings_agenda, size = LetterSizes.s16)
        val built = chair?.let { w.meetings_built(it.name) }.orEmpty()
        Say("$built ${w.meetings_cost(planned.requests)}".trim(), size = LetterSizes.s13, color = colors.muted)
        Column {
            edit.topics.forEachIndexed { at, topic ->
                Row(Modifier.fillMaxWidth().heightIn(min = 56.dp), Arrangement.spacedBy(12.dp), Alignment.CenterVertically) {
                    // On a phone a line is moved by the buttons of its own box.
                    IconButton(
                        Icons.menu,
                        w.meetings_reorder(topic.title),
                        { if (!state.watches) open(at) },
                        size = 44.dp,
                        drawn = 18.dp,
                        ink = colors.outline,
                    )
                    Row(
                        Modifier
                            .weight(1f)
                            .heightIn(min = 44.dp)
                            .clickable(enabled = !state.watches, role = Role.Button) { open(at) }
                            .testTag("topic"),
                        Arrangement.spacedBy(12.dp),
                        Alignment.CenterVertically,
                    ) {
                        Say((at + 1).toString(), color = colors.muted, weight = FontWeight.SemiBold)
                        Say(topic.title, Modifier.weight(1f), weight = FontWeight.Medium, lines = 2)
                        topic.agentId?.let(state::agent)?.let { owner ->
                            BotFace(
                                owner.shape,
                                colors.named(owner.color),
                                Modifier.semantics { contentDescription = owner.name },
                                size = 28.dp,
                            )
                        }
                        Say(w.meetings_short(topic.minutes), size = LetterSizes.s13, color = colors.muted)
                    }
                }
            }
        }
        if (!state.watches && edit.topics.size < MOST_TOPICS) {
            val shape = RoundedCornerShape(14.dp)
            Row(
                Modifier
                    .fillMaxWidth()
                    .heightIn(min = 48.dp)
                    .clip(shape)
                    .background(colors.field)
                    .clickable(role = Role.Button) { open(edit.topics.size) }
                    .padding(horizontal = 14.dp)
                    .testTag("addTopic"),
                Arrangement.spacedBy(10.dp),
                Alignment.CenterVertically,
            ) {
                Icon(Icons.plus, colors.muted, size = 18.dp)
                Say(w.meetings_addTopic, color = colors.muted)
            }
        }
    }
}

/** How often, on what day, at what hour, and how much may be said. */
@Composable
private fun When(
    edit: MeetingEdit,
    participates: Boolean,
    change: (MeetingEdit) -> Unit,
) {
    val w = LocalWords.current
    val context = LocalContext.current
    Card(radius = 20.dp, padding = 18.dp) {
        Title(w.meetings_when, size = LetterSizes.s16)
        Segmented(w.meetings_when, EVERY.map { it to w.meetings_every[it].orEmpty() }, edit.every, { every ->
            val at = edit.at.ifEmpty { if (every == "once") "" else USUAL_HOUR }
            if (participates) change(edit.copy(every = every, at = at))
        })
        if (edit.every == "week") {
            val locale = Locale.forLanguageTag(w.language)
            val days =
                DayOfWeek.values().map {
                    it.value.toString() to it.getDisplayName(TextStyle.FULL, locale).replaceFirstChar(Char::uppercase)
                }
            Chosen(w.meetings_weekday, days, edit.weekday.toString(), participates) { change(edit.copy(weekday = it.toInt())) }
        }
        val at = edit.at.ifEmpty { "--:--" }
        Picked(w.meetings_hour, at, participates) {
            val (hour, minute) =
                edit.at
                    .ifEmpty { USUAL_HOUR }
                    .split(":")
                    .map(String::toInt)
            TimePickerDialog(
                context,
                { _, h, m -> change(edit.copy(at = "%02d:%02d".format(Locale.ROOT, h, m))) },
                hour,
                minute,
                DateFormat.is24HourFormat(context),
            ).show()
        }
        // What runs with nobody there has an end set by the person.
        if (edit.every != "once" || edit.at.isNotEmpty()) {
            val limits = listOf("" to w.meetings_usual) + LIMITS.map { it.toString() to w.meetings_speeches(it) }
            Chosen(w.meetings_limit, limits, edit.turnLimit?.toString().orEmpty(), participates) {
                change(edit.copy(turnLimit = it.toIntOrNull()))
            }
        }
    }
}

/** A field that opens something to choose from, with what was chosen on it. */
@Composable
private fun Picked(
    label: String,
    value: String,
    enabled: Boolean,
    open: () -> Unit,
) {
    val colors = LocalColors.current
    val shape = RoundedCornerShape(24.dp)
    Row(
        Modifier
            .fillMaxWidth()
            .heightIn(min = 48.dp)
            .clip(shape)
            .background(colors.panel)
            .border(1.dp, colors.outline, shape)
            .clickable(enabled = enabled, role = Role.DropdownList, onClick = open)
            .padding(horizontal = 16.dp, vertical = 10.dp),
        Arrangement.spacedBy(10.dp),
        Alignment.CenterVertically,
    ) {
        Say(label, Modifier.weight(1f), LetterSizes.s13, colors.muted)
        Say(value, size = LetterSizes.s16)
        Icon(Icons.chevronDown, colors.muted, size = 16.dp)
    }
}

@Composable
private fun Chosen(
    label: String,
    options: List<Pair<String, String>>,
    chosen: String,
    enabled: Boolean,
    choose: (String) -> Unit,
) {
    var open by rememberSaveable { mutableStateOf(false) }
    Picked(label, options.find { it.first == chosen }?.second.orEmpty(), enabled) { open = true }
    if (open) {
        Sheet(label, { open = false }) {
            Choice(options, chosen) {
                open = false
                choose(it)
            }
        }
    }
}

@Composable
private fun Seats(
    participates: Boolean,
    planned: Meeting,
    edit: MeetingEdit,
    members: List<Agent>,
    change: (MeetingEdit) -> Unit,
) {
    val w = LocalWords.current
    val colors = LocalColors.current
    Card(radius = 20.dp, padding = 18.dp) {
        Title(w.meetings_who, size = LetterSizes.s16)
        Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
            members.forEach { agent ->
                val sits = agent.id in edit.bots
                val chairs = agent.id == planned.chair
                val name =
                    when {
                        chairs -> w.meetings_conducts(agent.name)
                        agent.role.isNotEmpty() -> w.meetings_named(agent.name, agent.role.lowercase())
                        else -> agent.name
                    }
                val about =
                    when {
                        !sits -> w.meetings_out
                        chairs && planned.previous -> w.meetings_lastTime
                        else -> planned.bots.find { it.agentId == agent.id }?.task ?: w.meetings_prepares
                    }
                Switch(
                    name,
                    sits,
                    enabled = participates && !chairs,
                    content = {
                        BotFace(agent.shape, colors.named(agent.color), size = 44.dp)
                        Column(Modifier.weight(1f)) {
                            Say(name, weight = FontWeight.Medium)
                            Say(about, size = LetterSizes.s13, color = colors.muted)
                        }
                    },
                ) { on -> change(edit.copy(bots = if (on) edit.bots + agent.id else edit.bots - agent.id)) }
            }
        }
    }
}

/** One line of the agenda being changed, or a new one. */
@Composable
private fun TopicSheet(
    topic: TopicEdit?,
    bots: List<Agent>,
    save: (TopicEdit) -> Unit,
    remove: (() -> Unit)?,
    up: (() -> Unit)?,
    down: (() -> Unit)?,
    close: () -> Unit,
) {
    val w = LocalWords.current
    var title by rememberSaveable { mutableStateOf(topic?.title.orEmpty()) }
    var agentId by rememberSaveable { mutableStateOf(topic?.agentId.orEmpty()) }
    var minutes by rememberSaveable { mutableStateOf((topic?.minutes ?: USUAL_MINUTES).toString()) }
    Sheet(w.meetings_topic, close) {
        Say(w.meetings_topicName, size = LetterSizes.s13, color = LocalColors.current.muted)
        Field(title, { title = it }, w.meetings_topicName, Modifier.testTag("topicName"))
        val owners = listOf("" to w.meetings_everyone) + bots.map { it.id to it.name }
        Chosen(w.meetings_whose, owners, agentId, true) { agentId = it }
        Say(w.meetings_minutes, size = LetterSizes.s13, color = LocalColors.current.muted)
        Field(minutes, { minutes = it }, w.meetings_minutes, keyboard = KeyboardType.Number)
        if (up != null || down != null) {
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                up?.let { Button(w.board_up, it, height = 44.dp) }
                down?.let { Button(w.board_down, it, height = 44.dp) }
            }
        }
        remove?.let { Button(w.meetings_remove, it, look = Look.Quiet, height = 44.dp) }
        Button(
            w.form_save,
            {
                val named = title.trim()
                if (named.isNotEmpty()) {
                    val count = (minutes.trim().toIntOrNull() ?: 1).coerceIn(1, MOST_MINUTES)
                    save(TopicEdit(topic?.id, named, agentId.ifEmpty { null }, count))
                }
            },
            Modifier.fillMaxWidth().testTag("saveTopic"),
            Look.Strong,
        )
    }
}
