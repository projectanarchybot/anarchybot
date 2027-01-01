// What came from another app, and what to do with it (web/src/share/ShareSheet.svelte). Nothing is
// sent before the person presses.
package anarchy.app.screens

import anarchy.app.MainActivity
import anarchy.app.Shared
import anarchy.app.graph
import anarchy.app.ui.Button
import anarchy.app.ui.Choice
import anarchy.app.ui.Field
import anarchy.app.ui.Menu
import anarchy.app.ui.Say
import anarchy.app.ui.Sheet
import anarchy.app.ui.Submit
import anarchy.shared.generated.Art
import anarchy.shared.generated.Icons
import anarchy.shared.generated.LetterSizes
import anarchy.shared.look.Icon
import anarchy.shared.look.LocalColors
import anarchy.shared.look.LocalWords
import anarchy.shared.state.TeamState
import anarchy.shared.state.newId
import android.text.format.Formatter
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.shape.RoundedCornerShape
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
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import okhttp3.RequestBody.Companion.asRequestBody

private const val DECIDE = "decide"
private const val TASK = "task"
private const val PUT = "put"

private val CARD = RoundedCornerShape(22.dp)

/** Where a message can be put: a conversation, or one still to be begun with a bot. */
private class Into(
    val id: String,
    val name: String,
    val botId: String? = null,
)

@Composable
fun ShareSheet(
    activity: MainActivity,
    state: TeamState,
    way: Way,
    shared: Shared,
) {
    val w = LocalWords.current
    val colors = LocalColors.current
    // A bot chosen in the list of the system is where it goes; the person may still choose otherwise.
    var chosen by rememberSaveable { mutableStateOf(if (shared.bot == null) DECIDE else PUT) }
    var into by rememberSaveable { mutableStateOf("") }
    var note by rememberSaveable { mutableStateOf("") }
    var picking by remember { mutableStateOf(false) }
    // Who reads it and decides: the assistant, or else the first bot there is.
    val helper = state.bots.firstOrNull()
    val conversations = state.workspace?.conversations.orEmpty()
    val targets =
        conversations.map { Into(it.id, it.title) } +
            state.bots
                .filter { bot -> conversations.none { it.agentIds == listOf(bot.id) } }
                .map { Into(it.id, it.name, it.id) }
    val choices = listOfNotNull(DECIDE.takeIf { helper != null }, TASK.takeIf { helper != null }, PUT.takeIf { targets.isNotEmpty() })
    val choice = chosen.takeIf { it in choices } ?: choices.firstOrNull()
    val asked =
        shared.bot?.let { bot ->
            conversations.filter { it.agentIds == listOf(bot) }.maxByOrNull { it.updatedAt }?.id ?: bot
        }
    val target = targets.find { it.id == into.ifEmpty { asked } } ?: targets.firstOrNull()
    val some = shared.files.isNotEmpty() || shared.text.isNotEmpty()

    fun send() {
        val request =
            when (choice) {
                DECIDE -> w.share_decideRequest
                TASK -> w.share_taskRequest
                else -> if (note.isBlank()) w.share_putRequest else ""
            }
        val written = listOf(request, note.trim(), shared.text).filter { it.isNotEmpty() }.joinToString("\n\n")
        val files = shared.files.map { it.name to it.asRequestBody() }
        val existing = target?.takeIf { choice == PUT && it.botId == null }
        val id = existing?.id ?: newId()
        val team = listOfNotNull(if (choice == PUT) target?.botId else helper?.id)
        activity.graph.tell {
            if (existing != null) {
                attach(id, files)
                send(id, written)
            } else {
                create(team, written, id, files = files)
            }
        }
        activity.shared = null
        way.go(Place.Chat(id))
    }

    Sheet(w.share_title, { activity.shared = null }) {
        shared.files.forEach { file ->
            val context = LocalContext.current
            Row(
                Modifier
                    .fillMaxWidth()
                    .heightIn(min = 76.dp)
                    .background(colors.field, CARD)
                    .padding(horizontal = 14.dp, vertical = 8.dp),
                Arrangement.spacedBy(12.dp),
                Alignment.CenterVertically,
            ) {
                Icon(Icons.fileText, colors.yellow, size = 44.dp)
                Column {
                    Say(file.name, weight = FontWeight.SemiBold, lines = 1)
                    Say(Formatter.formatShortFileSize(context, file.length()), size = LetterSizes.s13, color = colors.muted)
                }
            }
        }
        if (shared.text.isNotEmpty()) {
            Say(shared.text, Modifier.fillMaxWidth().background(colors.field, CARD).padding(16.dp, 12.dp), lines = 4)
        }
        shared.refused?.let { Failure(w.refusal[it].orEmpty()) }
        if (!some) Say(w.share_empty, color = colors.muted)
        if (state.workspace != null && helper == null) NoBot(way)
        choices.forEach { one ->
            val on = one == choice
            val choose = { chosen = one }
            when (one) {
                DECIDE -> Doing(Icons.sparkle, colors.violet, w.share_decides(helper?.name.orEmpty()), w.share_decidesDetail, on, choose)
                TASK -> Doing(Icons.listChecks, colors.green, w.share_task, w.share_taskDetail, on, choose)
                else -> Doing(Icons.messageCircle, colors.blue, w.share_put, w.share_putDetail, on, choose)
            }
        }
        if (choice == PUT) {
            Button(target?.name.orEmpty(), { picking = true }, Modifier.fillMaxWidth().testTag("into"))
        }
        if (choice != null) {
            Field(note, { note = it }, w.share_note)
            Submit(w.send, ::send, Modifier.testTag("shareSend"), enabled = some)
        }
    }
    if (picking) {
        Menu(w.share_which, targets.map { one -> Choice(one.name) { into = one.id } }, { picking = false })
    }
}

/** One of the things that can be done with what came, with what it means under its name. */
@Composable
private fun Doing(
    art: Art,
    tone: Color,
    name: String,
    detail: String,
    on: Boolean,
    choose: () -> Unit,
) {
    val colors = LocalColors.current
    Row(
        Modifier
            .fillMaxWidth()
            .heightIn(min = 68.dp)
            .clip(CARD)
            .border(if (on) 2.dp else 1.dp, if (on) colors.blue else colors.line, CARD)
            .selectable(on, role = Role.RadioButton, onClick = choose)
            .padding(horizontal = 14.dp, vertical = 8.dp),
        Arrangement.spacedBy(12.dp),
        Alignment.CenterVertically,
    ) {
        Icon(art, tone, size = 40.dp)
        Column(Modifier.weight(1f)) {
            Say(name, weight = FontWeight.SemiBold)
            Say(detail, size = LetterSizes.s13, color = colors.muted)
        }
        if (on) Icon(Icons.check, colors.blueInk, size = 20.dp)
    }
}
