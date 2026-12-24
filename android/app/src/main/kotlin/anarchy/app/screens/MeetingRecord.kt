// The record of a meeting that ended: what it came to, what was decided and the tasks the person
// confirms. As web/src/meetings/RecordCard.svelte at the width of a phone.
package anarchy.app.screens

import anarchy.app.MainActivity
import anarchy.app.ui.Button
import anarchy.app.ui.Card
import anarchy.app.ui.Look
import anarchy.app.ui.Say
import anarchy.app.ui.Switch
import anarchy.app.ui.Title
import anarchy.shared.contract.Meeting
import anarchy.shared.contract.MeetingCommands
import anarchy.shared.contract.Point
import anarchy.shared.generated.Icons
import anarchy.shared.generated.LetterSizes
import anarchy.shared.look.BotFace
import anarchy.shared.look.Icon
import anarchy.shared.look.LocalColors
import anarchy.shared.look.LocalWords
import anarchy.shared.look.named
import anarchy.shared.state.TeamState
import android.icu.text.ListFormatter
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.paneTitle
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import java.util.Locale
import kotlin.math.roundToInt

private const val MINUTE_MS = 60_000.0

@Composable
fun RecordCard(
    activity: MainActivity,
    state: TeamState,
    meeting: Meeting,
    open: Boolean,
    toggle: () -> Unit,
) {
    val w = LocalWords.current
    val colors = LocalColors.current
    val (failed, order) = rememberMeetingOrder(activity)
    val began = meeting.startedAt ?: 0
    val minutes = (((meeting.endedAt ?: began) - began) / MINUTE_MS).roundToInt().coerceAtLeast(1)
    val title = w.meetings_recordShort(minutes)
    val tasks = meeting.points.filter { it.kind == "task" }
    val chosen = tasks.count { !it.confirmed && it.kept }
    val confirms = meeting.toBoard && state.participates

    Card(Modifier.testTag("record").semantics { paneTitle = title }) {
        CardTop(title, began)
        meeting.summary?.let { Say(it) }
        val missed = meeting.bots.filter { it.missed }.map { state.agent(it.agentId).name }
        if (missed.isNotEmpty()) {
            val names = ListFormatter.getInstance(Locale.forLanguageTag(w.language)).format(missed)
            Say(w.meetings_unanswered(names), size = LetterSizes.s13, color = colors.muted)
        }
        val decided = meeting.points.filter { it.kind == "decided" }
        if (decided.isNotEmpty()) {
            Column {
                Title(w.meetings_decided, size = LetterSizes.s16)
                decided.forEach { point ->
                    Row(Modifier.heightIn(min = 40.dp), Arrangement.spacedBy(12.dp), Alignment.CenterVertically) {
                        Icon(Icons.check, colors.greenInk, size = 18.dp)
                        Say(point.text)
                    }
                }
            }
        }
        val asks = meeting.points.filter { it.kind == "open" }
        if (asks.isNotEmpty()) {
            Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
                Title(w.meetings_needsYou, size = LetterSizes.s16)
                asks.forEach { OpenPoint(activity, state, meeting.conversationId, it) }
            }
        }
        if (tasks.isNotEmpty()) {
            Column {
                Title(w.meetings_tasks, size = LetterSizes.s16)
                tasks.forEach { point ->
                    if (confirms && !point.confirmed) {
                        Switch(point.text, point.kept, content = { Task(state, point) }) { kept ->
                            order(MeetingCommands.keep(meeting.id, point.id, kept))
                        }
                    } else {
                        Row(Modifier.fillMaxWidth().heightIn(min = 52.dp), Arrangement.spacedBy(12.dp), Alignment.CenterVertically) {
                            Task(state, point)
                        }
                    }
                }
            }
        }
        Failure(failed)
        if (confirms && chosen > 0) {
            Button(w.meetings_put(chosen), { order(MeetingCommands.confirm(meeting.id)) }, Modifier.fillMaxWidth(), Look.Strong)
        }
        if (meeting.firstMessage != null) {
            Button(if (open) w.call_hideSaid else w.call_seeSaid, toggle, Modifier.fillMaxWidth(), height = 44.dp)
        }
    }
}

@Composable
private fun RowScope.Task(
    state: TeamState,
    point: Point,
) {
    val w = LocalWords.current
    val colors = LocalColors.current
    point.agentId?.let(state::agent)?.let { BotFace(it.shape, colors.named(it.color), size = 32.dp) }
    Column(Modifier.weight(1f)) {
        Say(point.text, weight = FontWeight.Medium)
        val under =
            listOfNotNull(
                point.agentId?.let { state.agent(it).name },
                point.due?.let { w.dueDay(it) },
                w.meetings_onBoard.takeIf { point.confirmed },
            )
        Say(under.joinToString(", "), size = LetterSizes.s13, color = colors.muted)
    }
}
