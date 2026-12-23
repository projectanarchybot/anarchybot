// A message: the person's on the right, a bot's with its face and name and, under them, what it
// said, the steps it took and what it asks.
package anarchy.app.screens

import anarchy.app.MainActivity
import anarchy.app.ui.Markdown
import anarchy.app.ui.Say
import anarchy.app.ui.step
import anarchy.app.ui.whenOf
import anarchy.shared.contract.Message
import anarchy.shared.contract.Step
import anarchy.shared.generated.Icons
import anarchy.shared.generated.LetterSizes
import anarchy.shared.look.BotFace
import anarchy.shared.look.Icon
import anarchy.shared.look.LocalColors
import anarchy.shared.look.LocalWords
import anarchy.shared.look.named
import anarchy.shared.state.TeamState
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp

@Composable
fun MessageRow(
    activity: MainActivity,
    state: TeamState,
    message: Message,
    queued: Boolean,
) {
    val colors = LocalColors.current
    val w = LocalWords.current
    val agentId = message.agentId
    if (agentId == null) {
        Column(Modifier.fillMaxWidth(), horizontalAlignment = Alignment.End) {
            val shape = RoundedCornerShape(22.dp, 22.dp, 8.dp, 22.dp)
            Box(Modifier.fillMaxWidth(0.84f), Alignment.CenterEnd) {
                SelectionContainer {
                    Say(
                        message.text,
                        Modifier.background(colors.strong, shape).padding(horizontal = 16.dp, vertical = 11.dp),
                        LetterSizes.s16,
                        colors.onStrong,
                    )
                }
            }
            if (queued) Say(w.app_queued, size = LetterSizes.s13, color = colors.muted)
            message.readBy?.let { Say(w.readBy(state.agent(it).name), size = LetterSizes.s13, color = colors.blueInk) }
        }
        return
    }
    val agent = state.agent(agentId)
    Column(Modifier.fillMaxWidth(), Arrangement.spacedBy(8.dp)) {
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
            BotFace(agent.shape, colors.named(agent.color), size = 30.dp)
            Say(agent.name, weight = FontWeight.SemiBold)
            Say(whenOf(message.at), size = LetterSizes.s13, color = colors.muted)
        }
        message.routine?.let { Say(w.fromRoutine(it), size = LetterSizes.s13, color = colors.muted) }
        message.app?.let { Say(w.fromApp(it), size = LetterSizes.s13, color = colors.muted) }
        message.asked?.let { Say(w.askedBy(state.agent(it.agentId).name, it.task), size = LetterSizes.s13, color = colors.muted) }
        if (message.text.isNotEmpty()) SelectionContainer { Markdown(message.text) }
        if (message.steps.isNotEmpty()) Steps(message.id, message.steps)
        message.approval?.let { ApprovalCard(activity, agent.name, it) }
    }
}

/** "3 passos", which open into what each one was. */
@Composable
private fun Steps(
    messageId: String,
    steps: List<Step>,
) {
    val colors = LocalColors.current
    val w = LocalWords.current
    var open by rememberSaveable(messageId) { mutableStateOf(false) }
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
                .padding(horizontal = 16.dp),
            Arrangement.spacedBy(10.dp),
            Alignment.CenterVertically,
        ) {
            val running = steps.any { it.status == "running" }
            Icon(Icons.check, if (running) colors.muted else colors.green)
            Say(w.stepsDone(steps.size), Modifier.weight(1f))
            Icon(Icons.chevronDown, colors.muted, size = 16.dp)
        }
        if (!open) return@Column
        steps.forEach { step ->
            Row(Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 6.dp), Arrangement.spacedBy(8.dp)) {
                val form = if (step.status == "running") 0 else 1
                Say("${w.step(step.kind, form)} ${step.target}", Modifier.weight(1f), LetterSizes.s13)
                Say(w.stepStatus[step.status] ?: step.status, Modifier.widthIn(min = 48.dp), LetterSizes.s13, colors.muted)
            }
        }
    }
}
