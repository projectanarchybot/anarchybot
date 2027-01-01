// The call with a bot, and the meeting of a group, which is the same call where who speaks changes.
// As web/src/calls/CallScreen.svelte at the width of a phone.
package anarchy.app.screens

import anarchy.app.MainActivity
import anarchy.app.call.LiveCall
import anarchy.app.graph
import anarchy.app.ui.Button
import anarchy.app.ui.Card
import anarchy.app.ui.IconButton
import anarchy.app.ui.Look
import anarchy.app.ui.Markdown
import anarchy.app.ui.Say
import anarchy.app.ui.stopwatch
import anarchy.shared.contract.Activity
import anarchy.shared.contract.Agent
import anarchy.shared.contract.Approval
import anarchy.shared.contract.Conversation
import anarchy.shared.contract.Meeting
import anarchy.shared.contract.MeetingCommands
import anarchy.shared.generated.Art
import anarchy.shared.generated.Icons
import anarchy.shared.generated.LetterSize
import anarchy.shared.generated.LetterSizes
import anarchy.shared.look.BotFace
import anarchy.shared.look.Icon
import anarchy.shared.look.LocalColors
import anarchy.shared.look.LocalWords
import anarchy.shared.look.named
import anarchy.shared.state.TeamState
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.hideFromAccessibility
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.max
import androidx.compose.ui.unit.min
import kotlinx.coroutines.delay

/** How long an answered request stays on screen, to show what it was answered with. */
private const val ANSWERED_MS = 3_000L

private val SUBTITLE = LetterSize(20f, 28f)

/** With letters this large the face gives way to what is said, down to no less than this. */
private const val LARGE_LETTERS = 1.5f
private val SMALLEST_FACE = 96.dp

@Composable
fun CallScreen(
    activity: MainActivity,
    state: TeamState,
    call: LiveCall,
    minimize: () -> Unit,
) {
    val w = LocalWords.current
    val graph = activity.graph
    val id = call.conversationId
    val view by call.view.collectAsState()
    val conversation = state.conversations[id] ?: Conversation(id = id, agentIds = listOf(call.agentId))

    // A meeting is kept after it ends, while what closes it is still being said.
    var sitting by rememberSaveable(id) { mutableStateOf<String?>(null) }
    val going = conversation.meetings.find { it.state == "going" }
    if (going != null && sitting != going.id) sitting = going.id
    val planned = conversation.meetings.find { it.state == "planned" }
    if (sitting == null && planned != null) sitting = planned.id
    val meeting = conversation.meetings.find { it.id == sitting }

    // Who of a meeting spoke last, kept between one turn and the next.
    var spoke by rememberSaveable(id) { mutableStateOf<String?>(null) }
    meeting?.speaker?.let { if (spoke != it) spoke = it }
    val speaker = if (meeting == null) call.agentId else spoke ?: meeting.chair
    val agent = state.agent(speaker)
    var seeing by rememberSaveable(id) { mutableStateOf(false) }
    val agenda = meeting?.takeIf { seeing }

    Column(Modifier.fillMaxSize()) {
        CallHeader(agent, meeting, agenda != null, view.since, minimize) { seeing = !seeing }
        BoxWithConstraints(Modifier.weight(1f).fillMaxWidth()) {
            val room = maxHeight
            val widest = min(if (meeting == null) 320.dp else 250.dp, maxWidth - 56.dp)
            var said by remember { mutableIntStateOf(0) }
            val density = LocalDensity.current
            val face =
                if (density.fontScale < LARGE_LETTERS) {
                    widest
                } else {
                    // The space above and below the two, and between them.
                    min(widest, max(room - with(density) { said.toDp() } - 44.dp, SMALLEST_FACE))
                }
            Column(
                Modifier
                    .fillMaxWidth()
                    .verticalScroll(rememberScrollState())
                    .testTag("callBody"),
                horizontalAlignment = Alignment.CenterHorizontally,
            ) {
                if (agenda != null) {
                    MeetingSide(state, agenda, Modifier.padding(horizontal = 16.dp).padding(bottom = 12.dp))
                } else {
                    Column(
                        Modifier.fillMaxWidth().heightIn(min = room).padding(horizontal = 28.dp, vertical = 12.dp),
                        Arrangement.spacedBy(20.dp, Alignment.CenterVertically),
                        Alignment.CenterHorizontally,
                    ) {
                        CallFace(agent, view.talk.state, view.talk.muted, face) {
                            if (call.view.value.talk.state == "speaking") call.spoken else call.heard
                        }
                        if (meeting != null) {
                            val name =
                                if (agent.role.isEmpty()) agent.name else w.meetings_named(agent.name, agent.role.lowercase())
                            Say(name, size = LetterSizes.s14, color = LocalColors.current.muted)
                        }
                        Column(
                            Modifier.onSizeChanged { said = it.height },
                            Arrangement.spacedBy(20.dp),
                            Alignment.CenterHorizontally,
                        ) {
                            Spoken(activity, state, conversation, meeting, call)
                        }
                    }
                    if (meeting == null) {
                        Beside(state, conversation, speaker, view.talk.shown)
                    }
                }
            }
        }
        Footer(activity, state, call, conversation, meeting, speaker, agenda != null)
    }
}

@Composable
private fun CallHeader(
    agent: Agent,
    meeting: Meeting?,
    agenda: Boolean,
    since: Long?,
    minimize: () -> Unit,
    toggle: () -> Unit,
) {
    val w = LocalWords.current
    Row(
        Modifier.fillMaxWidth().heightIn(min = 60.dp).padding(horizontal = 12.dp),
        Arrangement.spacedBy(8.dp),
        Alignment.CenterVertically,
    ) {
        IconButton(Icons.chevronDown, w.call_minimize, minimize, size = 44.dp, drawn = 22.dp)
        Column(Modifier.weight(1f), horizontalAlignment = Alignment.CenterHorizontally) {
            val title =
                when {
                    agenda -> w.meetings_agenda
                    else -> meeting?.title ?: agent.name
                }
            Say(title, size = LetterSizes.s16, weight = FontWeight.SemiBold, lines = 1)
            val under =
                when {
                    agenda && meeting != null -> w.meetings_left(minutesLeft(meeting))
                    meeting != null -> w.placeOf(meeting)
                    else -> stopwatch(if (since == null) 0 else rememberNow() - since)
                }
            Say(under, size = LetterSizes.s13, color = LocalColors.current.muted, lines = 1)
        }
        if (meeting != null) {
            IconButton(Icons.menu, w.meetings_seeAgenda, toggle, size = 44.dp)
        } else {
            Spacer(Modifier.size(44.dp))
        }
    }
}

/** What is said, or what only the person can settle in its place. */
@Composable
private fun Spoken(
    activity: MainActivity,
    state: TeamState,
    conversation: Conversation,
    meeting: Meeting?,
    call: LiveCall,
) {
    val w = LocalWords.current
    val colors = LocalColors.current
    val view by call.view.collectAsState()
    val talk = view.talk
    val how = if (view.held) "onHold" else talk.state
    // The face says the rest.
    if (how == "calling" || how == "onHold") {
        Say(
            w.call_states[how].orEmpty(),
            Modifier.semantics { liveRegion = LiveRegionMode.Polite },
            LetterSizes.s13,
            colors.muted,
            FontWeight.Medium,
        )
    }
    val asks = meeting?.takeIf { it.asking }?.points?.lastOrNull { it.kind == "open" }
    if (asks != null) {
        OpenPoint(activity, state, conversation.id, asks)
    } else {
        // Read by the eyes only: the voice is saying it.
        Column(
            Modifier.fillMaxWidth().testTag("subtitles").semantics { hideFromAccessibility() },
            horizontalAlignment = Alignment.CenterHorizontally,
        ) {
            Say(talk.current?.text ?: talk.said, size = SUBTITLE, weight = FontWeight.Medium, align = TextAlign.Center)
            talk.next?.let { Say(it.text, size = SUBTITLE, color = colors.muted, weight = FontWeight.Medium, align = TextAlign.Center) }
        }
    }
    talk.endingSoon?.let {
        Say(
            w.call_endingSoon(it),
            Modifier.semantics { liveRegion = LiveRegionMode.Polite },
            LetterSizes.s13,
            colors.muted,
        )
    }
}

/** Who else is at work while these two talk, and what was put on the screen to be read. */
@Composable
private fun Beside(
    state: TeamState,
    conversation: Conversation,
    speaker: String,
    shown: String,
) {
    val w = LocalWords.current
    val others = conversation.activities.filter { it.state == "working" && it.agentId != speaker }
    if (others.isEmpty() && shown.isEmpty()) return
    Column(Modifier.padding(start = 16.dp, end = 16.dp, bottom = 12.dp), Arrangement.spacedBy(12.dp)) {
        if (others.isNotEmpty()) {
            Card(radius = 20.dp, padding = 12.dp) { others.forEach { Other(state, it) } }
        }
        if (shown.isNotEmpty()) {
            Card(Modifier.testTag("onScreen"), radius = 20.dp, padding = 18.dp) {
                Say(w.call_onScreen, size = LetterSizes.s16, weight = FontWeight.SemiBold)
                Markdown(shown)
            }
        }
    }
}

@Composable
private fun Other(
    state: TeamState,
    activity: Activity,
) {
    val w = LocalWords.current
    val colors = LocalColors.current
    val agent = state.agent(activity.agentId)
    Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(12.dp), Alignment.CenterVertically) {
        BotFace(agent.shape, colors.named(agent.color), size = 40.dp, state = "working")
        Say(w.atWork(agent.name, activity).orEmpty(), Modifier.weight(1f), LetterSizes.s13, lines = 1)
        activity.since?.let { Say(stopwatch(rememberNow() - it), size = LetterSizes.s13, color = colors.greenInk) }
    }
}

/** The request on screen, the camera, what is wrong with the sound, the box, the round and the controls. */
@Composable
private fun Footer(
    activity: MainActivity,
    state: TeamState,
    call: LiveCall,
    conversation: Conversation,
    meeting: Meeting?,
    speaker: String,
    agenda: Boolean,
) {
    val w = LocalWords.current
    val graph = activity.graph
    val view by call.view.collectAsState()
    val participates = !state.watches
    var writing by rememberSaveable(call.conversationId) { mutableStateOf(false) }
    var draft by rememberSaveable(call.conversationId) { mutableStateOf("") }
    val camera = rememberCamera(activity, call)

    Column(
        Modifier.fillMaxWidth().padding(start = 12.dp, end = 12.dp, bottom = 16.dp),
        Arrangement.spacedBy(12.dp),
        Alignment.CenterHorizontally,
    ) {
        if (participates) Asked(activity, state, conversation, speaker, call)
        if (view.showing) ShowingCard(activity, call, state.agent(speaker).name)
        if (camera.refused) {
            Warning(Icons.camera, w.call_noCamera, w.app_noCamera, w.call_ok, other = { SettingsButton(44.dp) }) {
                camera.seen()
            }
        }
        if (view.talk.muted && view.talk.unheard) {
            Warning(Icons.micOff, w.call_noSound, w.call_notHeard(state.agent(speaker).name), w.call_unmute) { call.mute() }
        }
        if (writing) {
            AskBox(draft, { draft = it }, onSend = {
                val text = draft.trim()
                draft = ""
                val answering = conversation.activities.any { it.agentId == speaker && it.state == "working" }
                val steer = speaker.takeIf { answering && meeting == null }
                graph.tell { send(call.conversationId, text, steer) }
            })
        }
        if (meeting != null && !agenda) Round(activity, state, conversation.id, meeting, speaker)
        Island {
            MuteControl(call, view.talk.muted)
            if (meeting != null && participates) {
                Control(Icons.hand, w.meetings_pass, { graph.tell { ask(MeetingCommands.pass(meeting.id)) } })
            }
            val seen =
                (if (meeting != null) conversation.agentIds else listOf(call.agentId))
                    .map(state::agent)
                    .any { it.engine != "acp" && !it.model.startsWith("@") }
            if (seen) {
                OnOff(Icons.camera, w.call_camera, view.showing) { camera.press() }
            }
            Control(Icons.keyboard, w.call_write, { writing = !writing }, pressed = writing)
            Control(
                Icons.phoneOff,
                if (meeting != null) w.meetings_finish else w.call_hangUp,
                {
                    // A meeting going on is ended with its record, and the call ends once that is said.
                    if (meeting?.state == "going" && participates) {
                        graph.tell { ask(MeetingCommands.end(meeting.id)) }
                    } else {
                        call.hangUp()
                    }
                },
                fill = LocalColors.current.red,
            )
        }
    }
}

/** The request a bot makes during the call, on screen so that a yes said may answer it. */
@Composable
private fun Asked(
    activity: MainActivity,
    state: TeamState,
    conversation: Conversation,
    speaker: String,
    call: LiveCall,
) {
    val asked = conversation.messages.lastOrNull { it.approval != null } ?: return
    val approval: Approval = asked.approval ?: return
    var kept by rememberSaveable(call.conversationId) { mutableStateOf<String?>(null) }
    LaunchedEffect(approval.id, approval.answer) {
        if (approval.answer == null) {
            kept = approval.id
            call.cardShown(approval.id)
        } else {
            delay(ANSWERED_MS)
            kept = null
        }
    }
    if (kept == approval.id) ApprovalCard(activity, state, call.conversationId, state.agent(asked.agentId ?: speaker).name, approval)
}

@Composable
fun Warning(
    art: Art,
    title: String,
    detail: String,
    action: String,
    /** A second way on, drawn before the first. */
    other: (@Composable () -> Unit)? = null,
    press: () -> Unit,
) {
    val colors = LocalColors.current
    val shape = RoundedCornerShape(30.dp)
    Row(
        Modifier
            .fillMaxWidth()
            .heightIn(min = 60.dp)
            .background(colors.panel, shape)
            .border(1.5.dp, colors.orange, shape)
            .padding(start = 16.dp, end = 8.dp, top = 6.dp, bottom = 6.dp)
            .semantics { liveRegion = LiveRegionMode.Polite },
        Arrangement.spacedBy(10.dp),
        Alignment.CenterVertically,
    ) {
        Icon(art, colors.orangeInk, Modifier.width(20.dp), size = 20.dp)
        Column(Modifier.weight(1f)) {
            Say(title, weight = FontWeight.SemiBold, lines = 2)
            Say(detail, size = LetterSizes.s13, color = colors.muted, lines = 2)
        }
        other?.invoke()
        Button(action, press, look = Look.Strong, height = 44.dp)
    }
}
