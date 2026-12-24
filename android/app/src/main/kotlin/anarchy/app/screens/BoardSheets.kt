// What the board asks of the person: a new task or a change to one, and which bot does it.
package anarchy.app.screens

import anarchy.app.MainActivity
import anarchy.app.graph
import anarchy.app.ui.Button
import anarchy.app.ui.Field
import anarchy.app.ui.Look
import anarchy.app.ui.Option
import anarchy.app.ui.Say
import anarchy.app.ui.Sheet
import anarchy.app.ui.Submit
import anarchy.app.ui.dayFor
import anarchy.app.ui.dayPicker
import anarchy.shared.contract.Agent
import anarchy.shared.contract.Commands
import anarchy.shared.contract.Item
import anarchy.shared.generated.LetterSizes
import anarchy.shared.look.BotFace
import anarchy.shared.look.LocalColors
import anarchy.shared.look.LocalWords
import anarchy.shared.look.named
import anarchy.shared.state.TeamState
import anarchy.shared.state.newId
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.unit.dp
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put

/** The longest a name may be. */
internal const val TITLE_MOST = 200

/** What a field of a sheet is called. */
@Composable
fun Label(text: String) = Say(text, size = LetterSizes.s13, color = LocalColors.current.muted)

/** Who does it, one of the bots. `none` is what choosing no bot says; without it, one has to be chosen. */
@Composable
private fun WhoDoes(
    bots: List<Agent>,
    chosen: String,
    choose: (String) -> Unit,
    none: String? = null,
) {
    val colors = LocalColors.current
    Label(LocalWords.current.board_who)
    if (none != null) Option(none, chosen.isEmpty(), { choose("") })
    bots.forEach { bot ->
        Option(bot.name, chosen == bot.id, { choose(bot.id) }) {
            BotFace(bot.shape, colors.named(bot.color), size = 32.dp)
        }
    }
}

/** `item` is the task being changed; without one it is a new one, with `title` to begin with. */
@Composable
fun TaskSheet(
    activity: MainActivity,
    state: TeamState,
    item: Item?,
    title: String,
    onClose: () -> Unit,
) {
    val w = LocalWords.current
    // What it opened with, not what arrives while it is filled in.
    val start = remember { item }
    var name by rememberSaveable { mutableStateOf(start?.title ?: title) }
    var notes by rememberSaveable { mutableStateOf(start?.text.orEmpty()) }
    var bot by rememberSaveable { mutableStateOf(start?.agentId.orEmpty()) }
    var day by rememberSaveable { mutableStateOf(start?.day.orEmpty()) }
    val pickDay = dayPicker(day) { day = it }

    fun save() {
        val agent = state.bots.find { it.id == bot }?.name ?: "none".takeIf { start?.agentId != null }
        val task =
            buildJsonObject {
                put("title", name.trim())
                put("text", notes.trim())
                agent?.let { put("agent", it) }
                if (day != start?.day.orEmpty()) put("date", day)
                put("id", start?.id ?: newId())
                put("version", start?.version ?: 0)
                if (start == null) put("kind", "task")
            }
        activity.graph.tell { write(Commands.saveItem(task)) }
        onClose()
    }
    Sheet(if (start == null) w.board_add else w.board_change, onClose) {
        Label(w.form_name)
        Field(name, { name = it.take(TITLE_MOST) }, w.form_name, Modifier.testTag("taskName"))
        Label(w.board_notes)
        Field(notes, { notes = it }, w.board_notes, lines = 4)
        WhoDoes(state.bots, bot, { bot = it }, w.board_later)
        Label(w.board_when)
        Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(8.dp)) {
            Button(if (day.isEmpty()) w.board_when else w.dayFor(day), pickDay, Modifier.weight(1f).testTag("taskDay"))
            if (day.isNotEmpty()) Button(w.remove, { day = "" }, look = Look.Quiet)
        }
        Submit(w.form_save, ::save, Modifier.testTag("saveTask"), enabled = name.isNotBlank())
    }
}

@Composable
fun PickSheet(
    state: TeamState,
    submit: String,
    onClose: () -> Unit,
    picked: (Agent) -> Unit,
) {
    var chosen by rememberSaveable {
        mutableStateOf(
            state.bots
                .firstOrNull()
                ?.id
                .orEmpty(),
        )
    }
    Sheet(LocalWords.current.board_pickTitle, onClose) {
        WhoDoes(state.bots, chosen, { chosen = it })
        val bot = state.bots.find { it.id == chosen }
        Submit(
            submit,
            {
                if (bot != null) picked(bot)
                onClose()
            },
            enabled = bot != null,
        )
    }
}
