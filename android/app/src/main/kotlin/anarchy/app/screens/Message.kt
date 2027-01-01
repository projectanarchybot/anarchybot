// A message: the person's on the right, a bot's with its face and name and, under them, what it
// said, the steps it took and what it asks.
package anarchy.app.screens

import anarchy.app.MainActivity
import anarchy.app.ui.Choice
import anarchy.app.ui.Markdown
import anarchy.app.ui.Menu
import anarchy.app.ui.Say
import anarchy.app.ui.step
import anarchy.app.ui.took
import anarchy.app.ui.whenOf
import anarchy.shared.contract.Attachment
import anarchy.shared.contract.Message
import anarchy.shared.contract.Step
import anarchy.shared.generated.Icons
import anarchy.shared.generated.LetterSizes
import anarchy.shared.look.BotFace
import anarchy.shared.look.Icon
import anarchy.shared.look.LocalColors
import anarchy.shared.look.LocalWords
import anarchy.shared.look.named
import anarchy.shared.look.pageWords
import anarchy.shared.state.TeamState
import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.semantics.CustomAccessibilityAction
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.customActions
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp

@Composable
fun MessageRow(
    activity: MainActivity,
    state: TeamState,
    conversationId: String,
    message: Message,
    queued: Boolean,
    /** What the person said aloud to write this message. */
    recording: Attachment? = null,
    /** Whether it answers something said aloud. */
    spoken: Boolean = false,
    /** Given where one may answer this message of a bot: what "Responder" does, by the menu or by dragging. */
    onReply: (() -> Unit)? = null,
) {
    val colors = LocalColors.current
    val w = LocalWords.current
    val agentId = message.agentId
    val form = message.form
    if (agentId == null && form != null) {
        // What a form brought is from outside the house: it stands on the side of what comes in.
        val running =
            state.workspace
                ?.runs
                .orEmpty()
                .any { it.conversationId == conversationId && it.state == "running" }
        FormCard(state, form, message.at, running)
        return
    }
    if (agentId == null) {
        Column(Modifier.fillMaxWidth(), horizontalAlignment = Alignment.End) {
            state.otherPerson(message.by)?.let { Say(it, size = LetterSizes.s13, color = colors.muted) }
            message.quotes.forEach { QuotedAbove(it.piece) }
            val shape = RoundedCornerShape(22.dp, 22.dp, 8.dp, 22.dp)
            Box(Modifier.fillMaxWidth(0.84f), Alignment.CenterEnd) {
                Column(Modifier.background(colors.strong, shape).padding(horizontal = 16.dp, vertical = 11.dp)) {
                    recording?.let { Recorded(activity, it) }
                    SelectionContainer { Say(message.text, size = LetterSizes.s16, color = colors.onStrong) }
                }
            }
            if (queued) Say(w.app_queued, size = LetterSizes.s13, color = colors.muted)
            message.readBy?.let { Say(w.readBy(state.agent(it).name), size = LetterSizes.s13, color = colors.blueInk) }
        }
        return
    }
    val agent = state.agent(agentId)
    // A bot is listened to once it is done writing.
    val listens = state.workspace?.voice == "on" && !message.open && message.text.isNotEmpty()
    var menu by remember { mutableStateOf(false) }
    var reporting by rememberSaveable(message.id) { mutableStateOf(false) }
    val pages = pageWords()
    val choices =
        buildList {
            if (onReply != null) add(Choice(pages.conversing_reply, Icons.cornerUpLeft, chosen = onReply))
            if (listens) add(Choice(w.voice_listen, Icons.volume) { listenTo(activity, message.id, w.language) })
            // Anybody who reads an answer may report it, a guest too, once it is whole.
            if (!message.open && message.text.isNotEmpty()) add(Choice(pages.report_menu, Icons.triangleAlert) { reporting = true })
        }
    val held =
        if (choices.isEmpty()) {
            Modifier
        } else {
            Modifier.combinedClickable(onLongClickLabel = choices.first().name, onLongClick = { menu = true }) {}.semantics {
                customActions =
                    choices.map { choice ->
                        CustomAccessibilityAction(choice.name) {
                            choice.chosen()
                            true
                        }
                    }
            }
        }
    if (menu) Menu(agent.name, choices, { menu = false })
    if (reporting) ReportSheet(activity, conversationId, message.id) { reporting = false }
    Dragged(onReply) {
        Column(Modifier.fillMaxWidth(), Arrangement.spacedBy(8.dp)) {
            Row(held, Arrangement.spacedBy(8.dp), Alignment.CenterVertically) {
                BotFace(agent.shape, colors.named(agent.color), size = 30.dp)
                Say(agent.name, weight = FontWeight.SemiBold)
                Say(whenOf(message.at), size = LetterSizes.s13, color = colors.muted)
            }
            message.routine?.let { Say(w.fromRoutine(it), size = LetterSizes.s13, color = colors.muted) }
            message.app?.let { Say(w.fromApp(it), size = LetterSizes.s13, color = colors.muted) }
            message.asked?.let { Say(w.askedBy(state.agent(it.agentId).name, it.task), size = LetterSizes.s13, color = colors.muted) }
            if (message.text.isNotEmpty()) SelectionContainer { Markdown(message.text) }
            if (message.steps.isNotEmpty()) Steps(message.id, message.steps)
            message.card?.widget?.let { WidgetOffer(activity, message.id, it) }
            message.approval?.let { ApprovalCard(activity, state, conversationId, agent.name, it) }
            if (listens) Listen(activity, message.id, spoken)
        }
    }
}

/** Only what can be replied to is dragged. */
@Composable
private fun Dragged(
    onReply: (() -> Unit)?,
    content: @Composable () -> Unit,
) = if (onReply == null) content() else SwipeToReply(onReply, content)

/** "3 passos", which open into what each one was. One step alone is shown as it is. */
@Composable
private fun Steps(
    messageId: String,
    steps: List<Step>,
) {
    val colors = LocalColors.current
    val w = LocalWords.current
    var open by rememberSaveable(messageId) { mutableStateOf(false) }
    if (steps.size == 1) {
        val shape = RoundedCornerShape(16.dp)
        Box(
            Modifier
                .fillMaxWidth()
                .background(colors.panel, shape)
                .border(1.dp, colors.line, shape)
                .padding(horizontal = 14.dp, vertical = 10.dp),
        ) { StepLine(steps.first()) }
        return
    }
    val shape = RoundedCornerShape(18.dp)
    Column(
        Modifier
            .fillMaxWidth()
            .background(colors.panel, shape)
            .border(1.dp, colors.line, shape)
            .clip(shape),
    ) {
        Row(
            Modifier
                .fillMaxWidth()
                .heightIn(min = 48.dp)
                .clickable(role = Role.Button) { open = !open }
                .padding(horizontal = 14.dp),
            Arrangement.spacedBy(10.dp),
            Alignment.CenterVertically,
        ) {
            StepMark(steps.last().status)
            Say(w.stepsDone(steps.size), Modifier.weight(1f))
            Icon(Icons.chevronDown, colors.muted, size = 16.dp)
        }
        if (!open) return@Column
        Column(Modifier.padding(start = 14.dp, end = 14.dp, bottom = 10.dp), Arrangement.spacedBy(2.dp)) {
            steps.forEach { StepLine(it) }
        }
    }
}

@Composable
private fun StepLine(step: Step) {
    val w = LocalWords.current
    Row(Modifier.fillMaxWidth().heightIn(min = 28.dp), Arrangement.spacedBy(10.dp), Alignment.CenterVertically) {
        StepMark(step.status)
        Say("${w.step(step.kind, if (step.status == "running") 0 else 1)} ${step.target}", Modifier.weight(1f))
        step.tookMs?.let { Say(took(it), size = LetterSizes.s13, color = LocalColors.current.muted) }
    }
}

/** A ring that turns while the step runs, then how it ended. */
@Composable
private fun StepMark(status: String) {
    val colors = LocalColors.current
    val said = LocalWords.current.stepStatus[status] ?: status
    val named = Modifier.size(20.dp).semantics { contentDescription = said }
    if (status == "running") {
        val turn by rememberInfiniteTransition(label = "step").animateFloat(
            0f,
            360f,
            infiniteRepeatable(tween(900, easing = LinearEasing)),
            label = "turn",
        )
        Canvas(named.padding(2.dp)) { drawArc(colors.blue, turn, 270f, useCenter = false, style = Stroke(2.dp.toPx())) }
    } else {
        Box(named.background(if (status == "done") colors.green else colors.red, CircleShape), Alignment.Center) {
            Icon(if (status == "done") Icons.check else Icons.x, Color.White, size = 13.dp)
        }
    }
}
