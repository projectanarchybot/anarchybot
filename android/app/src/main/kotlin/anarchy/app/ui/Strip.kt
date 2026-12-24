// Work step by step, from left to right: the strip of a flow and the bars of how far it went
// (web/src/flows/flow.ts and web/src/ui/Strip.svelte).
package anarchy.app.ui

import anarchy.shared.contract.FlowRun
import anarchy.shared.generated.Icons
import anarchy.shared.generated.LetterSizes
import anarchy.shared.generated.Words
import anarchy.shared.look.BotFace
import anarchy.shared.look.Icon
import anarchy.shared.look.LocalColors
import anarchy.shared.look.LocalWords
import anarchy.shared.look.named
import anarchy.shared.state.TeamState
import androidx.compose.foundation.border
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp

private class Step(
    /** Nothing for a step of the person. */
    val agentId: String?,
    val label: String,
    val sub: String,
    val state: String,
    val waiting: Boolean,
)

/** Where a step of a run stands: done, now or later. */
private fun FlowRun.markOf(at: Int): String =
    when (steps.getOrNull(at)?.state) {
        "done" -> "done"
        "doing", "waiting" -> "now"
        else -> "later"
    }

private fun stripOf(
    run: FlowRun,
    w: Words,
): List<Step> =
    run.steps.flatMapIndexed { index, step ->
        // A way the run did not go has no place in where it stands.
        if (step.state == "notTaken") return@flatMapIndexed emptyList()
        val label = step.title ?: step.task
        val state = run.markOf(index)
        val waiting = step.state == "waiting"
        // A flow that is over did not get past this step, and says so instead of claiming it is at it.
        val stopped = state == "now" && run.state != "running"
        val over =
            if (!stopped) {
                null
            } else if (run.state == "failed") {
                w.strip_failed
            } else {
                w.strip_stopped
            }
        val said = mapOf("done" to w.strip_done, "now" to w.strip_now, "later" to w.strip_later).getValue(state)
        val sub = over ?: if (waiting) w.strip_waiting else said
        if (step.agentId == null) {
            return@flatMapIndexed listOf(Step(null, label, if (state == "later") w.strip_yourTurn else sub, state, waiting))
        }
        val own = Step(step.agentId, label, sub, state, waiting && !step.wait)
        when {
            !step.wait -> listOf(own)
            // What it waits for before starting is the person, who comes before it.
            waiting ->
                listOf(
                    Step(null, w.strip_approve, over ?: w.strip_waiting, state, true),
                    Step(step.agentId, label, w.strip_later, "later", false),
                )
            state == "later" -> listOf(Step(null, w.strip_approve, w.strip_yourTurn, state, false), own)
            else -> listOf(Step(null, w.strip_approve, w.strip_done, "done", false), own)
        }
    }

/** It scrolls sideways when it does not fit. */
@Composable
fun Strip(
    state: TeamState,
    run: FlowRun,
    modifier: Modifier = Modifier,
) {
    val colors = LocalColors.current
    val w = LocalWords.current
    val steps = stripOf(run, w)
    Row(modifier.fillMaxWidth().horizontalScroll(rememberScrollState()).semantics { contentDescription = run.name }) {
        steps.forEachIndexed { index, step ->
            if (index > 0) {
                val reached = steps[index - 1].state == "done"
                Box(Modifier.height(48.dp).width(16.dp), Alignment.Center) {
                    Icon(Icons.chevronRight, if (reached) colors.greenInk else colors.outline, size = 16.dp)
                }
            }
            Column(
                Modifier.width(76.dp).semantics(mergeDescendants = true) {},
                Arrangement.spacedBy(8.dp),
                Alignment.CenterHorizontally,
            ) {
                if (step.agentId != null) {
                    val agent = state.agent(step.agentId)
                    val face =
                        when {
                            step.state == "done" -> "done"
                            step.state == "later" -> "resting"
                            step.waiting -> "waiting"
                            else -> "working"
                        }
                    BotFace(
                        agent.shape,
                        colors.named(agent.color),
                        Modifier.semantics { contentDescription = agent.name },
                        48.dp,
                        face,
                    )
                } else {
                    Box(
                        Modifier.size(48.dp).border(2.dp, if (step.waiting) colors.orange else colors.outline, CircleShape),
                        Alignment.Center,
                    ) { Say(w.you, size = LetterSizes.s13, weight = FontWeight.SemiBold) }
                }
                Say(step.label, size = LetterSizes.s14, weight = FontWeight.SemiBold, align = TextAlign.Center, lines = 2)
                val tint =
                    when {
                        step.state == "done" -> colors.blueInk
                        step.state == "later" -> colors.muted
                        step.waiting -> colors.orangeInk
                        else -> colors.greenInk
                    }
                val sub = if (step.agentId == null && step.state == "later") w.you else step.sub
                Say(sub, size = LetterSizes.s12, color = tint, weight = FontWeight.Medium, align = TextAlign.Center, lines = 2)
            }
        }
    }
}

/** One bar for each step, lit where it was reached. How far it went is also written beside it. */
@Composable
fun RunProgress(
    run: FlowRun,
    waiting: Boolean,
) = Segments(
    run.steps.indices.map { run.markOf(it) == "done" || (run.markOf(it) == "now" && run.state == "running") },
    if (waiting) LocalColors.current.orange else LocalColors.current.green,
)
