// What looks after a bot, on the ⋯ of its page (web/src/care): pausing it, keeping it out of the
// lists, retiring it with somebody to see to its routines, and bringing it back.
package anarchy.app.screens

import anarchy.app.MainActivity
import anarchy.app.graph
import anarchy.app.ui.Button
import anarchy.app.ui.Choice
import anarchy.app.ui.IconButton
import anarchy.app.ui.Menu
import anarchy.app.ui.Option
import anarchy.app.ui.Say
import anarchy.app.ui.Sheet
import anarchy.app.ui.Submit
import anarchy.shared.contract.Agent
import anarchy.shared.contract.BotCommands
import anarchy.shared.contract.Commands
import anarchy.shared.contract.Retiring
import anarchy.shared.generated.Icons
import anarchy.shared.look.BotFace
import anarchy.shared.look.LocalColors
import anarchy.shared.look.LocalWords
import anarchy.shared.look.named
import anarchy.shared.look.pageWords
import anarchy.shared.state.PageQuestions
import anarchy.shared.state.TeamState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.unit.dp
import java.time.LocalDate
import java.time.LocalTime
import java.time.ZoneId

/** When a pause until tomorrow ends, as web/src/care/hours.ts counts it. */
private const val MORNING = 7

private fun tomorrowMorning(): Long =
    LocalDate
        .now()
        .plusDays(1)
        .atTime(LocalTime.of(MORNING, 0))
        .atZone(ZoneId.systemDefault())
        .toInstant()
        .toEpochMilli()

@Composable
internal fun BotCare(
    activity: MainActivity,
    state: TeamState,
    bot: Agent,
    failed: (String) -> Unit,
    /** What the page puts on top of the menu. */
    first: List<Choice>,
    retired: () -> Unit,
) {
    val pages = pageWords()
    var open by rememberSaveable { mutableStateOf(false) }
    var retiring by rememberSaveable { mutableStateOf(false) }
    IconButton(Icons.ellipsis, pages.teamCare_more, { open = true }, size = 44.dp)
    if (open) {
        val hidden = bot.id in state.arranged.hidden
        val choices =
            if (bot.retired) {
                listOf(Choice(pages.teamCare_bringBack) { activity.change(BotCommands.unretire(bot.id), failed) })
            } else {
                val paused = bot.pausedUntil != null
                val pause =
                    Choice(if (paused) pages.teamCare_resume else pages.teamCare_pauseTomorrow) {
                        val until = tomorrowMorning().takeUnless { paused }
                        activity.change(Commands.pause(listOf(bot.id), until), failed)
                    }
                // The one the person talks to first is never out of the lists nor out of work.
                listOfNotNull(
                    pause,
                    Choice(if (hidden) pages.teamCare_showInList else pages.teamCare_hide) {
                        activity.graph.tell { write(Commands.hide(listOf(bot.id), !hidden)) }
                    }.takeIf { bot.id != state.assistantId },
                    Choice(pages.teamCare_retireMenu) { retiring = true }.takeIf { bot.id != state.assistantId },
                )
            }
        Menu(pages.teamCare_more, first + choices, { open = false })
    }
    if (retiring) Retire(activity, state, bot, failed, { retiring = false }, retired)
}

@Composable
private fun Retire(
    activity: MainActivity,
    state: TeamState,
    bot: Agent,
    failed: (String) -> Unit,
    onClose: () -> Unit,
    retired: () -> Unit,
) {
    val w = LocalWords.current
    val pages = pageWords()
    val colors = LocalColors.current
    LaunchedEffect(bot.id) { activity.graph.tell { read(PageQuestions.retiring(bot.id)) } }
    val told = state.readAs("retiring:${bot.id}", Retiring.serializer())
    // Nothing chosen yet: the first that could, as the web; empty: nobody.
    var chosen by rememberSaveable { mutableStateOf<String?>(null) }
    val heir =
        chosen ?: told
            ?.heirs
            ?.firstOrNull()
            ?.agentId
            .orEmpty()
    Sheet(pages.teamCare_retireTitle(bot.name), onClose) {
        if (told == null) return@Sheet
        Say(pages.teamCare_keepsTalk(told.routines), color = colors.muted)
        told.heirs.forEach { one ->
            val other = state.agent(one.agentId)
            Option(other.name, heir == other.id, { chosen = other.id }, lead = {
                BotFace(other.shape, colors.named(other.color), size = 32.dp)
            })
        }
        Option("${pages.teamCare_nobody}: ${pages.teamCare_nobodyDetail}", heir.isEmpty(), { chosen = "" })
        Submit(pages.teamCare_retire, {
            onClose()
            activity.change(BotCommands.retire(bot.id, heir.ifEmpty { null }), failed) { retired() }
        })
        Button(w.cancel, onClose)
    }
}
