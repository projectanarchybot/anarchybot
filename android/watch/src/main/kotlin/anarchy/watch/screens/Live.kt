// The live call, the meeting of a team, its record and what only the person can decide in it.
package anarchy.watch.screens

import anarchy.shared.contract.Meeting
import anarchy.shared.contract.MeetingCommands
import anarchy.shared.contract.Point
import anarchy.shared.generated.Icons
import anarchy.shared.look.Icon
import anarchy.shared.look.LocalWords
import anarchy.watch.Page
import java.time.ZoneId
import kotlinx.coroutines.launch
import kotlinx.coroutines.CompletableDeferred
import androidx.compose.runtime.rememberCoroutineScope
import anarchy.shared.link.LinkState
import anarchy.shared.contract.Frame
import anarchy.watch.live.LiveCall
import anarchy.watch.ui.Ball
import anarchy.watch.ui.Both
import anarchy.watch.ui.Colors
import anarchy.watch.ui.Line
import anarchy.watch.ui.Pill
import anarchy.watch.ui.Screen
import anarchy.watch.ui.Small
import anarchy.watch.ui.Strong
import android.Manifest
import android.content.pm.PackageManager
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp

/** The bots and the groups there is a conversation with, to call or to meet. */
@Composable
fun Here.Calls() {
    val w = LocalWords.current
    val conversations = state.workspace?.conversations.orEmpty()
    val call = caller()
    Screen {
        Strong(w.call_phone, 15f, 20f)
        state.bots.forEach { bot ->
            conversations.find { it.agentIds == listOf(bot.id) }?.let { talk ->
                Line(bot.name, w.call_phone, onClick = { call(talk.id, null) }, leading = { Face(bot, 36.dp) })
            }
        }
        conversations.filter { it.agentIds.size > 1 }.forEach { group ->
            Line(
                group.title,
                w.app_watch_meeting,
                onClick = { open(Page.Team(group.id)) },
                leading = { Face(state.agent(group.agentIds.first()), 36.dp) },
            )
        }
    }
}

/** Opened while the screen shows it, so that the server tells of its meetings. */
@Composable
private fun Here.meetingOf(conversationId: String): Meeting? {
    LaunchedEffect(conversationId) { graph.tell { open(conversationId) } }
    return state.conversations[conversationId]?.meetings?.lastOrNull()
}

private fun Meeting.undecided(): List<Point> = points.filter { it.kind == "open" && it.options.isNotEmpty() }

/**
 * What a touch on "Ligar" or on the answer of a ring does: the microphone is asked for, the call
 * begins and its screen opens. A group with no meeting on the way has one marked first.
 */
@Composable
fun Here.caller(): (conversationId: String, ring: String?) -> Unit {
    var wanted by remember { mutableStateOf<Pair<String, String?>?>(null) }
    val scope = rememberCoroutineScope()
    val why = LocalWords.current.call_failed

    fun failed(conversationId: String) = open(Page.Phone(why, "#/conversa/$conversationId"))

    fun begin(
        conversationId: String,
        ring: String?,
    ) {
        if (graph.live == null) graph.live = LiveCall(activity.applicationContext, graph, conversationId, ring).also { it.start() }
        open(Page.Call(conversationId))
    }

    fun make(
        conversationId: String,
        ring: String?,
    ) {
        if (state.link != LinkState.Online) return failed(conversationId)
        val group =
            state.workspace
                ?.conversations
                ?.find { it.id == conversationId }
                ?.let { it.agentIds.size > 1 } == true
        val marked =
            state.conversations[conversationId]
                ?.meetings
                .orEmpty()
                .any { it.state != "ended" }
        if (ring != null || !group || marked) return begin(conversationId, ring)
        // The server only calls a group that has a meeting: as the web, it is marked on the way.
        scope.launch {
            val reply = CompletableDeferred<Frame.Reply>()
            graph.tell { ask(MeetingCommands.plan(conversationId, ZoneId.systemDefault().id)) { reply.complete(it) } }
            if (reply.await().error == null) begin(conversationId, null) else failed(conversationId)
        }
    }

    val permission =
        rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) { granted ->
            if (granted) wanted?.let { make(it.first, it.second) }
        }
    return { conversationId, ring ->
        if (activity.checkSelfPermission(Manifest.permission.RECORD_AUDIO) == PackageManager.PERMISSION_GRANTED) {
            make(conversationId, ring)
        } else {
            wanted = conversationId to ring
            permission.launch(Manifest.permission.RECORD_AUDIO)
        }
    }
}

@Composable
fun Here.CallScreen(conversationId: String) {
    val w = LocalWords.current
    val meeting = meetingOf(conversationId)
    val agents =
        state.workspace
            ?.conversations
            ?.find { it.id == conversationId }
            ?.agentIds
            .orEmpty()
    val call = graph.live
    // Hung up, by the person or by the server: the screen has nothing left to show. A refusal is said.
    LaunchedEffect(call == null) {
        if (call != null) return@LaunchedEffect
        if (graph.refused == conversationId) {
            graph.refused = null
            pages.replace(Page.Phone(w.call_failed, "#/conversa/$conversationId"))
        } else {
            pages.back()
        }
    }
    DisposableEffect(Unit) {
        activity.awake(true)
        onDispose { activity.awake(false) }
    }

    Screen(gap = if (agents.size > 1) 11.dp else 6.dp, side = 20.dp) {
        val group = agents.size > 1
        val since = call?.since
        if (group) {
            meeting?.title?.let { title -> Small(since?.let { "$title, ${since(it)}" } ?: title) }
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
                agents.take(4).forEach {
                    val speaking = it == meeting?.speaker
                    Face(state.agent(it), if (speaking) 56.dp else 38.dp, if (speaking) "listening" else "resting")
                }
            }
            meeting?.speaker?.let { Strong(w.app_watch_speaking(state.agent(it).name), 16f, 22f) }
        } else {
            agents.firstOrNull()?.let {
                Face(state.agent(it), 104.dp)
                Strong(state.agent(it).name)
            }
        }
        if (since == null) {
            Small(w.call_states["calling"].orEmpty())
        } else if (!group || meeting == null) {
            Small(since(since), Colors.green, 15f)
        }
        Row(horizontalArrangement = Arrangement.spacedBy(18.dp)) {
            val muted = call?.muted == true
            Ball(Icons.micOff, if (muted) w.app_watch_unmute else w.app_watch_mute, if (muted) Colors.blue else Colors.field) {
                call?.let { it.muted = !it.muted }
            }
            meeting?.takeIf { it.state == "going" }?.let { going ->
                Ball(Icons.hand, w.meetings_pass, Colors.violet) { graph.tell { ask(MeetingCommands.pass(going.id)) } }
            }
            Ball(Icons.phoneOff, w.app_watch_hangUp, Colors.red) { call?.hangUp() }
        }
        meeting?.undecided()?.firstOrNull()?.let { point ->
            Pill(point.text, width = 172.dp) { open(Page.Decide(conversationId, point.id)) }
        }
    }
}

/** A group: the meeting on, or the record of the last one. */
@Composable
fun Here.Team(conversationId: String) {
    val w = LocalWords.current
    val meeting = meetingOf(conversationId)
    val context = LocalContext.current
    val call = caller()
    Screen(gap = 9.dp) {
        if (meeting?.endedAt == null) {
            Strong(meeting?.title ?: w.app_watch_meeting, 17f, 23f)
            Pill(w.call_phone, strong = true) { call(conversationId, null) }
            return@Screen
        }
        val tasks = meeting.points.filter { it.kind == "task" }
        val mine = tasks.filter { it.agentId == null }
        Icon(Icons.listChecks, Colors.blue, size = 44.dp, lit = true)
        Strong("${w.app_watch_tasks(tasks.size)}, ${w.app_watch_yours(mine.size)}")
        mine.firstOrNull()?.let { Small(it.text) }
        Both {
            Pill(w.voice_listen, strong = true) { listen("minutes") }
            Pill(w.app_watch_onPhone) { openOnPhone(context, "#/conversa/$conversationId") }
        }
        meeting.undecided().forEach { point -> Line(point.text, onClick = { open(Page.Decide(conversationId, point.id)) }) }
        Pill(w.call_phone) { call(conversationId, null) }
    }
}

/** One of the choices of an open point, which goes into the record. */
@Composable
fun Here.Decide(page: Page.Decide) {
    val point =
        state.conversations[page.conversationId]
            ?.meetings
            ?.lastOrNull()
            ?.points
            ?.find { it.id == page.pointId }
    val w = LocalWords.current
    Screen {
        if (point == null) return@Screen
        Strong(point.text, 15f, 20f)
        point.options.forEach { option ->
            Line(
                option,
                onClick = {
                    graph.tell { send(page.conversationId, "${point.text} $option") }
                    pages.back()
                },
                leading = point.agentId?.let { { Face(state.agent(it), 32.dp) } },
            )
        }
        Pill(w.app_watch_talk, width = 116.dp, icon = Icons.mic) { open(Page.Talk(conversationId = page.conversationId)) }
    }
}
