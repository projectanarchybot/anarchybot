// What the screens say and draw of the bots together.
package anarchy.app.ui

import anarchy.shared.contract.Agent
import anarchy.shared.generated.Palette
import anarchy.shared.generated.Words
import anarchy.shared.look.BotFace
import anarchy.shared.look.LocalColors
import anarchy.shared.look.named
import anarchy.shared.state.TeamState
import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp

/** Faces one over the other, as web/src/ui/BotStack.svelte. */
@Composable
fun BotStack(
    agents: List<Agent>,
    size: Dp = 30.dp,
) {
    val colors = LocalColors.current
    Row(horizontalArrangement = Arrangement.spacedBy(size * -0.18f)) {
        agents.forEach { BotFace(it.shape, colors.named(it.color), size = size) }
    }
}

/** Who waits for the person, its face beside what it waits for. */
@Composable
fun WaitingBot(
    agent: Agent,
    said: @Composable ColumnScope.() -> Unit,
) {
    Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(12.dp), Alignment.CenterVertically) {
        BotFace(agent.shape, LocalColors.current.named(agent.color), size = 44.dp, state = "waiting")
        Column(Modifier.weight(1f), content = said)
    }
}

/** The colour of what a bot says of itself, by its state (STATE_TINTS of the web). */
fun Palette.stateInk(state: String): Color =
    when (state) {
        "waiting" -> orangeInk
        "working" -> greenInk
        "thinking" -> violetInk
        "done" -> blueInk
        else -> muted
    }

private const val WAVE_MS = 1_400
private const val DOTS = 3

/** Three dots that light one after the other: the sign of an answer on its way. */
@Composable
fun Dots(
    color: Color,
    modifier: Modifier = Modifier,
) {
    val wave by rememberInfiniteTransition(label = "dots").animateFloat(
        0f,
        DOTS.toFloat(),
        infiniteRepeatable(tween(WAVE_MS, easing = LinearEasing)),
        label = "wave",
    )
    Canvas(modifier.size(width = 20.dp, height = 8.dp)) {
        val radius = 2.dp.toPx()
        repeat(DOTS) {
            val behind = (wave - it + DOTS) % DOTS
            drawCircle(color, radius, Offset(radius + it * radius * DOTS, size.height / 2), alpha = 1f - behind / DOTS * 0.6f)
        }
    }
}

/** The part of a running flow a bot is doing now. */
private fun TeamState.partOf(agentId: String): String? =
    workspace
        ?.runs
        .orEmpty()
        .mapNotNull { run -> run.steps.getOrNull(run.step).takeIf { run.state == "running" } }
        .find { it.agentId == agentId }
        ?.let { it.title ?: it.task }

/** What a bot at work is at: its step, or else its part of a flow, or else the subject. As `atIt` of the web. */
fun TeamState.atIt(
    words: Words,
    agentId: String,
): String? {
    val working =
        workspace?.live.orEmpty().find { it.activity.agentId == agentId && it.activity.state == "working" } ?: return null
    return working.activity.step?.let(words::doing)
        ?: partOf(agentId)
        ?: workspace?.conversations?.find { it.id == working.conversationId }?.title
}

/** What is said of a bot beside its face: what waits, what it does now, or else `subject`. As `lineOf` of the web. */
fun TeamState.lineOf(
    words: Words,
    agentId: String,
    doing: String,
    subject: String?,
): String? {
    val waiting = workspace?.requests?.find { it.agentId == agentId }
    if (waiting != null) return words.request(waiting.approval.kind)
    return atIt(words, agentId) ?: if (doing == "working" || doing == "thinking") words.botState[doing] else subject
}
