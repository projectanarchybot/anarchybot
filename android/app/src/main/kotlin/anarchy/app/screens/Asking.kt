// A request of a bot: on the first screen and the list of requests as a card with "Ler", in its
// conversation with "Recusar", as the web on a phone.
package anarchy.app.screens

import anarchy.app.MainActivity
import anarchy.app.graph
import anarchy.app.ui.Button
import anarchy.app.ui.Card
import anarchy.app.ui.Field
import anarchy.app.ui.Look
import anarchy.app.ui.Say
import anarchy.app.ui.WaitingBot
import anarchy.app.ui.request
import anarchy.shared.contract.Approval
import anarchy.shared.contract.Command
import anarchy.shared.contract.Request
import anarchy.shared.contract.Way
import anarchy.shared.contract.Wire
import anarchy.shared.generated.LetterSizes
import anarchy.shared.generated.Words
import anarchy.shared.look.GeistMono
import anarchy.shared.look.LocalColors
import anarchy.shared.look.LocalWords
import anarchy.shared.look.pageWords
import anarchy.shared.state.TeamState
import androidx.compose.foundation.background
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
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
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import kotlinx.serialization.KSerializer

/** A sign in, a payment or a confirmation is written in a form the app does not have. */
private val WRITTEN = setOf("signIn", "pay", "confirm")

/** What only the person does, by writing it or by taking over the browser: never just allowed. */
private val BY_HAND = WRITTEN + "handover" + "location"

/** Nothing to allow for good: there is no identical request to come. */
private val ONCE = BY_HAND + setOf("step", "details", "adjust", "plan")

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

/** The ways a flow waits for the person to choose between, as `choicesOf` of the web (flows/path.ts). */
private fun TeamState.choices(
    conversationId: String,
    approval: Approval,
): List<Way> {
    val run = workspace?.runs?.find { it.conversationId == conversationId } ?: return emptyList()
    val step = run.steps.getOrNull(run.step)
    val theirs = step != null && (step.agentId == null || step.tookMs != null)
    return if (approval.kind == "step" && run.waiting && theirs && step.ways.size > 1) step.ways else emptyList()
}

/** The buttons that answer. On the first screen `read` goes beside allowing, and refusing is in the conversation. */
@Composable
fun Answers(
    activity: MainActivity,
    state: TeamState,
    conversationId: String,
    approval: Approval,
    read: (() -> Unit)?,
    /** Only yes and no, in these words. */
    pair: Pair<String, String>? = null,
) {
    val w = LocalWords.current
    val step = approval.kind == "step"
    var sent by remember(approval.id) { mutableStateOf(false) }
    var failed by remember(approval.id) { mutableStateOf("") }
    var added by rememberSaveable(approval.id) { mutableStateOf("") }

    // Sent once, and given back to be chosen again when the server does not take it.
    fun reply(
        answer: String,
        way: Int? = null,
    ) {
        sent = true
        failed = ""
        activity.graph.tell {
            answer(approval.id, answer, added.trim().ifEmpty { null }, way) { reason ->
                if (reason != null) {
                    sent = false
                    failed = w.refusal[reason] ?: reason
                }
            }
        }
    }

    Failure(failed)
    if (approval.kind == "location" && read == null) {
        Whereabouts(activity, approval, !sent) { reply("refuse") }
        return
    }
    if (pair != null) {
        val (yes, no) = pair
        Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(8.dp)) {
            Button(no, { reply("refuse") }, Modifier.weight(1f).testTag("refuse"), enabled = !sent)
            Button(yes, { reply("once") }, Modifier.weight(1f).testTag("allow"), Look.Strong, enabled = !sent)
        }
        return
    }
    if (step) Field(added, { added = it }, w.addForStep)
    val choices = state.choices(conversationId, approval)
    val refuse: @Composable (Modifier, Look) -> Unit = { modifier, look ->
        val label = if (step) w.stopHere else w.refuse
        Button(label, { reply("refuse") }, modifier.testTag("refuse"), look, enabled = !sent)
    }
    if (choices.isNotEmpty()) {
        Say(w.chooseWay, size = LetterSizes.s13, color = LocalColors.current.muted)
        choices.forEach { way ->
            Button(way.condition.orEmpty(), { reply("once", way.to) }, Modifier.fillMaxWidth(), enabled = !sent)
        }
        refuse(Modifier.fillMaxWidth(), Look.Quiet)
        return
    }
    Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(8.dp)) {
        if (read == null) refuse(Modifier.weight(1f), Look.Outline) else Button(w.requests_read, read, Modifier.weight(1f))
        if (approval.kind !in BY_HAND) {
            val allow =
                when {
                    read != null && approval.kind == "press" -> w.send
                    step -> w.goOn
                    else -> w.authorize
                }
            Button(allow, { reply("once") }, Modifier.weight(1f).testTag("allow"), Look.Strong, enabled = !sent)
        }
    }
    // In the conversation it is always offered; away from it, only to who turned the advanced mode on.
    if (approval.kind !in ONCE && (read == null || state.advanced)) {
        FlowRow(Modifier.fillMaxWidth(), Arrangement.Center) {
            Button(w.authorizeTurn, { reply("turn") }, look = Look.Quiet, height = 44.dp, enabled = !sent)
            if (!approval.eachTime) {
                Button(w.authorizeAlways, { reply("always") }, look = Look.Quiet, height = 44.dp, enabled = !sent)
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
    val minutes = ((approval.expiresAt - System.currentTimeMillis()) / MINUTE_MS).coerceAtLeast(0)
    val left = if (approval.expiresAt > 0 && minutes < SOON) w.requests_expiresIn(minutes.toInt()) else null
    Card(edge = if (first) colors.orange else colors.line) {
        WaitingBot(agent) {
            Say(w.request(approval.kind), size = LetterSizes.s16, weight = FontWeight.SemiBold)
            val under = listOfNotNull(agent.name, left?.lowercase()).joinToString(", ")
            Say(under, size = LetterSizes.s13, color = colors.muted, lines = 2)
        }
        val what = approval.command ?: approval.target
        if (what.isNotEmpty()) Command(what)
        // Who only looks reads it in its conversation.
        if (state.watches) {
            Button(w.requests_read, open, Modifier.fillMaxWidth())
        } else {
            Answers(activity, state, request.conversationId, approval, open)
        }
    }
}

/** The same request inside its conversation. */
@Composable
fun ApprovalCard(
    activity: MainActivity,
    state: TeamState,
    conversationId: String,
    name: String,
    approval: Approval,
) {
    val w = LocalWords.current
    val colors = LocalColors.current
    Card(edge = colors.orange) {
        Column {
            Say(w.wants(name, w.requestNames[approval.kind] ?: approval.kind), size = LetterSizes.s16, weight = FontWeight.SemiBold)
            val why = if (approval.proof) pageWords().browser_proof else approval.reason
            why?.let { Say(it, size = LetterSizes.s13, color = colors.muted) }
        }
        val what = approval.command ?: approval.target
        if (what.isNotEmpty()) Command(what)
        val answered = approval.answer
        if (answered != null) {
            Say(w.answers[answered] ?: answered, color = colors.muted)
            return@Card
        }
        if (approval.kind in WRITTEN) Say(w.app_fillInBrowser, size = LetterSizes.s13, color = colors.muted, lines = 3)
        if (!state.watches) Answers(activity, state, conversationId, approval, null)
    }
}

@Composable
fun Failure(text: String) {
    if (text.isEmpty()) return
    Say(text, Modifier.semantics { liveRegion = LiveRegionMode.Polite }, color = LocalColors.current.redInk)
}

/** Asks the server something a sheet waits for: what came, or why nothing did. */
internal class Answer<T> {
    var value by mutableStateOf<T?>(null)
    var failure by mutableStateOf("")

    fun ask(
        activity: MainActivity,
        words: Words,
        command: Command,
        field: String,
        serializer: KSerializer<T>,
        then: (T) -> Unit = {},
    ) = activity.graph.tell {
        askOnce(command) { reply ->
            val told = reply.body[field]
            if (told == null) {
                failure = words.refusal[reply.reason] ?: reply.error.orEmpty()
            } else {
                Wire.decodeFromJsonElement(serializer, told).let {
                    value = it
                    then(it)
                }
            }
        }
    }
}
