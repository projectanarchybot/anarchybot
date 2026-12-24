// What the bot says, read on the screen or spoken by the server.
package anarchy.watch.screens

import anarchy.shared.contract.Commands
import anarchy.shared.contract.Message
import anarchy.shared.generated.Icons
import anarchy.shared.generated.Words
import anarchy.shared.look.Icon
import anarchy.shared.look.LocalWords
import anarchy.watch.Page
import anarchy.watch.ui.Ball
import anarchy.watch.ui.Both
import anarchy.watch.ui.Colors
import anarchy.watch.ui.Pill
import anarchy.watch.ui.Say
import anarchy.watch.ui.Screen
import anarchy.watch.ui.Small
import anarchy.watch.ui.Strong
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.delay

/** An answer longer than this is read on the phone. */
private const val LONG = 600

/** What the server speaks: 24 000 samples a second. */
const val SPEECH_RATE = 24_000
private const val TICK_MS = 1_000L

private val MARKS = Regex("\\*\\*|__|`|(?m)^#{1,6} ")

/** The words of a message without the signs of how they are dressed. */
fun plain(text: String): String = text.replace(MARKS, "")

/** Why this answer is read on the phone, or nothing when the watch can show it. */
private fun tooMuch(
    text: String,
    words: Words,
): String? =
    when {
        text.lineSequence().any { it.trimStart().startsWith("|") } -> words.app_watch_hasTable
        "```" in text -> words.app_watch_hasDocument
        text.length > LONG -> words.app_watch_isLong
        else -> null
    }

@Composable
fun Here.Answer(page: Page.Answer) {
    val w = LocalWords.current
    val id = page.conversationId
    val conversation = state.conversations[id]
    val agentId =
        conversation?.agentIds?.firstOrNull()
            ?: state.workspace
                ?.conversations
                ?.find { it.id == id }
                ?.agentIds
                ?.firstOrNull()
    val request = state.workspace?.requests?.find { it.conversationId == id }
    LaunchedEffect(id) {
        graph.tell {
            open(id)
            watching(id)
        }
    }
    DisposableEffect(id) {
        onDispose {
            graph.player.stop()
            graph.tell { watching(null) }
        }
    }
    LaunchedEffect(request?.approval?.id) { request?.let { pages.replace(Page.Request(it.approval.id)) } }
    val last = conversation?.messages?.lastOrNull()
    val answer = last?.takeIf { it.agentId != null && it.text.isNotEmpty() && !it.open }
    val why = answer?.let { tooMuch(it.text, w) }
    LaunchedEffect(why) { why?.let { pages.replace(Page.Phone(it, "#/conversa/$id")) } }
    val bot = agentId?.let(state::agent)
    Screen(gap = 12.dp) {
        if (answer == null) {
            bot?.let { Face(it, 92.dp, "thinking") }
            val refused = state.refused[id]
            val queued = last != null && last.id in state.queued
            when {
                refused != null -> Say(w.refusal[refused.first] ?: w.unreachable)
                queued -> Small(w.app_queued)
                else -> Small(w.botState["thinking"].orEmpty())
            }
        } else {
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
                bot?.let { Face(it, 32.dp) }
                Say(bot?.name.orEmpty(), 14f, 19f, weight = FontWeight.SemiBold)
            }
            Say(plain(answer.text), 16f, 22f, modifier = Modifier.semantics { liveRegion = LiveRegionMode.Polite })
            Answered(page, answer)
        }
    }
}

/** What may be done with an answer: hear it, speak back, read it on the phone, take back a change. */
@Composable
private fun Here.Answered(
    page: Page.Answer,
    answer: Message,
) {
    val w = LocalWords.current
    val context = LocalContext.current
    val voice = state.workspace?.voice == "on"

    fun hear() = graph.player.toggle(answer.id, SPEECH_RATE, 0) { session.sound("/speak/${answer.id}?language=${graph.spoken()}") }

    if (page.finished) {
        Both {
            if (voice) Pill(w.voice_listen, strong = true, onClick = ::hear)
            Pill(w.app_watch_onPhone) { openOnPhone(context, "#/conversa/${page.conversationId}") }
        }
    } else {
        Row(horizontalArrangement = Arrangement.spacedBy(14.dp)) {
            if (voice) Ball(Icons.volume, w.voice_listen, size = 50.dp, onClick = ::hear)
            Ball(Icons.mic, w.app_watch_talk, Colors.violet, 50.dp) { open(Page.Talk(conversationId = page.conversationId)) }
        }
    }
    val change = answer.adjustments.lastOrNull { !it.undone && it.before != null }
    change?.let { Pill(w.app_watch_undo) { graph.tell { ask(Commands.undoAdjustment(it.id)) {} } } }
}

/** A thing the watch does not do: said why, and opened on the phone. */
@Composable
fun Here.OnPhone(
    why: String,
    place: String,
) {
    val w = LocalWords.current
    val context = LocalContext.current
    var said by remember { mutableStateOf<String?>(null) }
    Screen(gap = 12.dp) {
        Icon(Icons.smartphone, Colors.violet, size = 50.dp, lit = true)
        Strong(why, 17f, 23f)
        said?.let { Small(it) }
        Pill(w.app_watch_openOnPhone, strong = true, width = 172.dp) {
            said = w.app_watch_opened
            openOnPhone(context, place) { said = w.app_watch_noPhone }
        }
    }
}

/** What a bot is doing now, for how long, and the way to stop it. */
@Composable
fun Here.Working(page: Page.Working) {
    val w = LocalWords.current
    val live =
        state.workspace
            ?.live
            ?.find { it.conversationId == page.conversationId && it.activity.agentId == page.agentId }
            ?.activity
    LaunchedEffect(live == null) { if (live == null) pages.replace(Page.Answer(page.conversationId, finished = true)) }
    val step = live?.step
    Screen(gap = 9.dp) {
        Face(state.agent(page.agentId), 78.dp, "working")
        Strong(step?.let { listOfNotNull(w.step[it.kind], it.target).joinToString(" ") } ?: w.botState["working"].orEmpty(), 17f, 23f)
        live?.since?.let { Say(since(it), 13f, 18f, Colors.green) }
        Pill(w.app_watch_stop) { graph.tell { stop(page.conversationId, page.agentId) } }
    }
}

/** The time, told again while something on the screen counts with it. */
@Composable
fun rememberNow(): Long =
    produceState(System.currentTimeMillis()) {
        while (true) {
            delay(TICK_MS)
            value = System.currentTimeMillis()
        }
    }.value
