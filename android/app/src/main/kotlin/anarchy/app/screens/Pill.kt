// What a bot is doing in this conversation, in the black pill of the web.
package anarchy.app.screens

import anarchy.app.ui.Button
import anarchy.app.ui.Lit
import anarchy.app.ui.Look
import anarchy.app.ui.Say
import anarchy.app.ui.doing
import anarchy.app.ui.stopwatch
import anarchy.shared.contract.Activity
import anarchy.shared.generated.LetterSizes
import anarchy.shared.generated.Words
import anarchy.shared.link.LinkState
import anarchy.shared.look.BotFace
import anarchy.shared.look.LocalColors
import anarchy.shared.look.LocalWords
import anarchy.shared.look.named
import anarchy.shared.look.pageWords
import anarchy.shared.state.Session
import anarchy.shared.state.TeamState
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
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

internal const val SECOND_MS = 1_000L

/** What can be done from the pill: stop who is at work, go on with who stopped. */
fun Session.stopOrResume(
    conversationId: String,
    activity: Activity,
) = if (activity.state == "stopped" || activity.state == "failed") {
    resume(conversationId, activity.agentId)
} else {
    stop(conversationId, activity.agentId)
}

/** What a bot is at, in words; nothing for one that is at nothing. */
fun Words.atWork(
    name: String,
    activity: Activity,
): String? =
    when (activity.state) {
        "working" -> {
            val step = activity.step
            when {
                step != null -> pill_doing(name, doing(step).replaceFirstChar(Char::lowercase))
                activity.writing -> pill_writing(name)
                else -> pill_thinking(name)
            }
        }
        "queued" -> pill_queued(name)
        "waiting" -> pill_waiting(name)
        "stopped" -> pill_stopped(name)
        "failed" -> pill_failed(name)
        "paused" -> pill_paused(name)
        "limit" -> pill_limit(name)
        else -> null
    }

@Composable
fun Pill(
    state: TeamState,
    activity: Activity,
    act: () -> Unit,
) {
    val w = LocalWords.current
    val name = state.agent(activity.agentId).name
    val title = w.atWork(name, activity) ?: return
    // Only who is working right now has the light around.
    if (activity.state == "working") {
        Lit(Modifier.fillMaxWidth()) { Said(state, activity, title, act) }
    } else {
        Said(state, activity, title, act)
    }
}

@Composable
private fun Said(
    state: TeamState,
    activity: Activity,
    title: String,
    act: () -> Unit,
) {
    val colors = LocalColors.current
    val w = LocalWords.current
    val agent = state.agent(activity.agentId)
    val name = agent.name
    Row(
        Modifier
            .fillMaxWidth()
            .background(colors.pill, CircleShape)
            .padding(8.dp)
            .semantics { liveRegion = LiveRegionMode.Polite },
        Arrangement.spacedBy(12.dp),
        Alignment.CenterVertically,
    ) {
        BotFace(agent.shape, colors.named(agent.color), size = 40.dp, state = if (activity.state == "working") "working" else null)
        Column(Modifier.weight(1f)) {
            Say(title, color = Color.White, weight = FontWeight.SemiBold, lines = 2)
            activity.message?.let { Say(it, size = LetterSizes.s13, color = colors.pillMuted, lines = 2) }
        }
        when (activity.state) {
            "working" -> {
                activity.since?.let { Say(stopwatch(rememberNow() - it), size = LetterSizes.s16, color = colors.pillGreen) }
                Stop(w.pill_stop(name), act)
            }
            "queued" -> Stop(w.pill_stop(name), act)
            "stopped" -> Button(w.pill_resume, act, look = Look.Strong, height = 40.dp)
            "failed" -> Button(w.pill_retry, act, look = Look.Strong, height = 40.dp)
        }
    }
}

/** A red square in a ring, which TalkBack reads by its label. */
@Composable
private fun Stop(
    label: String,
    onClick: () -> Unit,
) {
    val red = LocalColors.current.pillRed
    Box(
        Modifier
            .size(48.dp)
            .testTag("stopPill")
            .border(2.dp, red, CircleShape)
            .clip(CircleShape)
            .clickable(role = Role.Button, onClick = onClick)
            .semantics { contentDescription = label },
        Alignment.Center,
    ) { Box(Modifier.size(14.dp).background(red, RoundedCornerShape(3.dp))) }
}

/** Said while the server is not there: what is written waits, and a touch tries at once. */
@Composable
fun Line(
    state: TeamState,
    modifier: Modifier = Modifier,
    retry: (() -> Unit)? = null,
) {
    val w = LocalWords.current
    val colors = LocalColors.current
    if (state.link !is LinkState.Offline) return
    Row(
        modifier
            .fillMaxWidth()
            .background(colors.orangeSoft, RoundedCornerShape(14.dp))
            .padding(12.dp)
            .testTag("offline")
            .semantics { liveRegion = LiveRegionMode.Polite },
        Arrangement.spacedBy(8.dp),
        Alignment.CenterVertically,
    ) {
        // Out because it is starting again: said as it is, and not as a fault.
        val coming = state.workspace?.restarting
        val pages = if (coming == null) null else pageWords()
        val said =
            if (coming == null || pages == null) {
                w.pill_offline
            } else {
                val what = if (coming.update) pages.care_restart_updating else pages.care_restart_restarting
                "$what. ${pages.care_restart_usually}"
            }
        Say(said, Modifier.weight(1f), LetterSizes.s13, colors.orangeInk)
        if (retry != null) Button(pages?.care_restart_tryNow ?: w.pill_retry, retry, height = 36.dp)
    }
}
