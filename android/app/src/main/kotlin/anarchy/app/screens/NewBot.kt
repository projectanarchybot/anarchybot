// Making a bot. Every one is the person's: nothing is filled in or chosen beforehand.
package anarchy.app.screens

import anarchy.app.MainActivity
import anarchy.app.graph
import anarchy.app.ui.Button
import anarchy.app.ui.Field
import anarchy.app.ui.Header
import anarchy.app.ui.Look
import anarchy.app.ui.Say
import anarchy.shared.generated.LetterSizes
import anarchy.shared.look.BotBody
import anarchy.shared.look.BotFace
import anarchy.shared.look.LocalColors
import anarchy.shared.look.LocalWords
import anarchy.shared.look.named
import anarchy.shared.state.TeamState
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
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
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp

@Composable
fun NewBotScreen(
    activity: MainActivity,
    state: TeamState,
    way: Way,
) {
    val w = LocalWords.current
    val colors = LocalColors.current
    var name by rememberSaveable { mutableStateOf("") }
    var does by rememberSaveable { mutableStateOf("") }
    var shape by rememberSaveable { mutableStateOf("") }
    var color by rememberSaveable { mutableStateOf("") }
    var sending by remember { mutableStateOf(false) }
    var failed by remember { mutableStateOf("") }
    Header(w.form_newAgent, way::back)
    Column(Modifier.fillMaxWidth().verticalScroll(rememberScrollState()).padding(16.dp), Arrangement.spacedBy(12.dp)) {
        if (state.participates) FromFile(activity, way, elsewhere = true)
        Say(w.form_name, size = LetterSizes.s13, color = colors.muted)
        Field(name, { name = it }, w.form_name, Modifier.testTag("botName"))
        Say(w.form_does, size = LetterSizes.s13, color = colors.muted)
        Field(does, { does = it }, w.form_does, Modifier.testTag("botDoes"), lines = 4)
        LookPicker(shape, color, { shape = it }) { color = it }
        Failure(failed)
        val ready = name.isNotBlank() && does.isNotBlank() && shape.isNotEmpty() && color.isNotEmpty()
        Button(
            w.createBot,
            {
                sending = true
                failed = ""
                activity.graph.tell {
                    addBot(name.trim(), does.trim(), shape, color) { reason ->
                        sending = false
                        if (reason == null) way.back() else failed = w.refusal[reason] ?: reason
                    }
                }
            },
            Modifier.fillMaxWidth().testTag("createBot"),
            Look.Strong,
            52.dp,
            enabled = ready && !sending && state.workspace != null,
        )
    }
}

/** The order the web shows the colours in (web/src/lib/agents.ts). */
private val COLOR_ORDER = listOf("violet", "orange", "blue", "green", "pink", "yellow")

/** The shape and the colour that tell a bot apart at a glance. Empty: none chosen yet. */
@Composable
internal fun LookPicker(
    shape: String,
    color: String,
    pickShape: (String) -> Unit,
    /** Whether each row has its name over it: the page of a bot shows them bare, as the web. */
    labelled: Boolean = true,
    pickColor: (String) -> Unit,
) {
    val w = LocalWords.current
    val colors = LocalColors.current
    if (labelled) Say(w.form_shape, size = LetterSizes.s13, color = colors.muted)
    FlowRow(Modifier.selectableGroup(), Arrangement.Center) {
        w.form_shapes.forEach { (key, label) ->
            val box = RoundedCornerShape(16.dp)
            val on = shape == key
            Box(
                Modifier
                    .size(48.dp)
                    .clip(box)
                    .background(if (on) colors.card else Color.Transparent)
                    .border(2.dp, if (on) colors.ink else Color.Transparent, box)
                    .selectable(on, role = Role.RadioButton) { pickShape(key) }
                    .testTag("shape-$key")
                    .semantics { contentDescription = label },
                Alignment.Center,
            ) {
                if (on && color.isNotEmpty()) {
                    BotFace(key, colors.named(color), size = 30.dp)
                } else {
                    BotBody(key, colors.outline, size = 30.dp)
                }
            }
        }
    }
    if (labelled) Say(w.form_color, size = LetterSizes.s13, color = colors.muted)
    FlowRow(Modifier.selectableGroup(), Arrangement.spacedBy(6.dp, Alignment.CenterHorizontally)) {
        w.form_colors.entries.sortedBy { COLOR_ORDER.indexOf(it.key) }.forEach { (key, label) ->
            Box(
                Modifier
                    .size(44.dp)
                    .clip(CircleShape)
                    .border(2.dp, if (color == key) colors.ink else Color.Transparent, CircleShape)
                    .selectable(color == key, role = Role.RadioButton) { pickColor(key) }
                    .testTag("color-$key")
                    .semantics { contentDescription = label },
                Alignment.Center,
            ) { Box(Modifier.size(32.dp).background(colors.named(key), CircleShape)) }
        }
    }
}
