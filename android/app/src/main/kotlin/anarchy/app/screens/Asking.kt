// A request of a bot: on the first screen and the list of requests as a card with "Ler", in its
// conversation with "Recusar", as the web on a phone.
package anarchy.app.screens

import anarchy.app.MainActivity
import anarchy.app.graph
import anarchy.app.ui.Button
import anarchy.app.ui.Card
import anarchy.app.ui.Look
import anarchy.app.ui.Say
import anarchy.app.ui.request
import anarchy.shared.contract.Approval
import anarchy.shared.contract.Request
import anarchy.shared.generated.LetterSizes
import anarchy.shared.look.BotFace
import anarchy.shared.look.GeistMono
import anarchy.shared.look.LocalColors
import anarchy.shared.look.LocalWords
import anarchy.shared.look.named
import anarchy.shared.state.TeamState
import androidx.compose.foundation.background
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp

/** A sign in or a payment is written in a form, and a place told, in what the app does not have yet. */
private val WRITTEN = setOf("signIn", "pay", "location")

/** What only the person does, by writing it or by taking over the browser: never just allowed. */
private val BY_HAND = WRITTEN + "handover"

/** From how close to the end the time left is said, in minutes. */
private const val SOON = 15L
private const val MINUTE_MS = 60_000L

/** What the person answers for, whole however long. */
@Composable
private fun Command(text: String) {
    Box(
        Modifier
            .fillMaxWidth()
            .heightIn(max = 200.dp)
            .background(LocalColors.current.field, RoundedCornerShape(14.dp))
            .verticalScroll(rememberScrollState())
            .horizontalScroll(rememberScrollState())
            .padding(horizontal = 16.dp, vertical = 12.dp),
    ) { Say(text, size = LetterSizes.s13, family = GeistMono) }
}

/** Sends the answer once, and gives it back to be chosen again when the server does not take it. */
@Composable
private fun rememberAnswer(
    activity: MainActivity,
    approvalId: String,
): Triple<Boolean, String, (String) -> Unit> {
    var sent by remember(approvalId) { mutableStateOf(false) }
    var failed by remember(approvalId) { mutableStateOf("") }
    val w = LocalWords.current
    return Triple(sent, failed) { answer ->
        sent = true
        failed = ""
        activity.graph.tell {
            answer(approvalId, answer) { reason ->
                if (reason != null) {
                    sent = false
                    failed = w.refusal[reason] ?: reason
                }
            }
        }
    }
}

@Composable
fun RequestCard(
    activity: MainActivity,
    state: TeamState,
    request: Request,
    first: Boolean,
    open: () -> Unit,
) {
    val w = LocalWords.current
    val colors = LocalColors.current
    val agent = state.agent(request.agentId)
    val approval = request.approval
    val sends = approval.kind == "press"
    val (sent, failed, answer) = rememberAnswer(activity, approval.id)
    val minutes = ((approval.expiresAt - System.currentTimeMillis()) / MINUTE_MS).coerceAtLeast(0)
    val left = if (approval.expiresAt > 0 && minutes < SOON) w.requests_expiresIn(minutes.toInt()) else null
    Card(edge = if (first) colors.orange else colors.line) {
        Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(12.dp), Alignment.CenterVertically) {
            BotFace(agent.shape, colors.named(agent.color), size = 44.dp, state = "waiting")
            Column(Modifier.weight(1f)) {
                Say(w.request(approval.kind), size = LetterSizes.s16, weight = FontWeight.SemiBold)
                val under = listOfNotNull(agent.name, left?.lowercase()).joinToString(", ")
                Say(under, size = LetterSizes.s13, color = colors.muted, lines = 2)
            }
        }
        val what = approval.command ?: approval.target
        if (what.isNotEmpty()) Command(what)
        Failure(failed)
        Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(8.dp)) {
            Button(w.requests_read, open, Modifier.weight(1f))
            if (approval.kind !in BY_HAND) {
                val allow =
                    when {
                        sends -> w.send
                        approval.kind == "step" -> w.goOn
                        else -> w.authorize
                    }
                Button(allow, { answer("once") }, Modifier.weight(1f).testTag("allow"), Look.Strong, enabled = !sent)
            }
        }
    }
}

/** The same request inside its conversation. */
@Composable
fun ApprovalCard(
    activity: MainActivity,
    name: String,
    approval: Approval,
) {
    val w = LocalWords.current
    val colors = LocalColors.current
    val (sent, failed, answer) = rememberAnswer(activity, approval.id)
    val step = approval.kind == "step"
    val once = approval.kind in BY_HAND || approval.kind in setOf("step", "adjust", "plan", "details")
    Card(edge = colors.orange) {
        Column {
            Say(w.wants(name, w.requestNames[approval.kind] ?: approval.kind), size = LetterSizes.s16, weight = FontWeight.SemiBold)
            approval.reason?.let { Say(it, size = LetterSizes.s13, color = colors.muted) }
        }
        val what = approval.command ?: approval.target
        if (what.isNotEmpty()) Command(what)
        Failure(failed)
        val answered = approval.answer
        if (answered != null) {
            Say(w.answers[answered] ?: answered, color = colors.muted)
            return@Card
        }
        if (approval.kind in WRITTEN) Say(w.app_fillInBrowser, size = LetterSizes.s13, color = colors.muted, lines = 3)
        Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(8.dp)) {
            Button(if (step) w.stopHere else w.refuse, { answer("refuse") }, Modifier.weight(1f).testTag("refuse"), enabled = !sent)
            if (approval.kind !in BY_HAND) {
                Button(
                    if (step) w.goOn else w.authorize,
                    { answer("once") },
                    Modifier.weight(1f).testTag("allow"),
                    Look.Strong,
                    enabled = !sent,
                )
            }
        }
        if (!once) {
            Row(Modifier.fillMaxWidth(), Arrangement.Center) {
                Button(w.authorizeTurn, { answer("turn") }, look = Look.Quiet, height = 44.dp, enabled = !sent)
                Button(w.authorizeAlways, { answer("always") }, look = Look.Quiet, height = 44.dp, enabled = !sent)
            }
        }
    }
}

@Composable
fun Failure(text: String) {
    if (text.isEmpty()) return
    Say(text, Modifier.semantics { liveRegion = LiveRegionMode.Polite }, color = LocalColors.current.redInk)
}
