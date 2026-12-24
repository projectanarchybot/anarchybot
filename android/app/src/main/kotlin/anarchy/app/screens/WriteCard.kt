// A sentence that fills the form below, to be seen and changed before anything is on
// (web/src/automations/WriteCard.svelte).
package anarchy.app.screens

import anarchy.app.MainActivity
import anarchy.app.graph
import anarchy.app.ui.Button
import anarchy.app.ui.Card
import anarchy.app.ui.Field
import anarchy.app.ui.Say
import anarchy.shared.contract.PageCommands
import anarchy.shared.generated.LetterSizes
import anarchy.shared.look.LocalColors
import anarchy.shared.look.LocalWords
import anarchy.shared.look.pageWords
import anarchy.shared.state.TeamState
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import kotlinx.serialization.json.JsonObject

private const val SENTENCE_MOST = 500

/** What was written, as one reads it before using it: who does it, when and what. */
class Told(
    val agentId: String,
    val line: String,
    val does: String,
)

/** `what` is `routine` or `automation`. */
@Composable
fun WriteCard(
    activity: MainActivity,
    state: TeamState,
    what: String,
    hint: String,
    told: (JsonObject) -> Told?,
    use: (JsonObject) -> Unit,
) {
    val w = LocalWords.current
    val pages = pageWords()
    val colors = LocalColors.current
    var sentence by rememberSaveable { mutableStateOf("") }
    var form by remember { mutableStateOf<JsonObject?>(null) }
    var failure by remember { mutableStateOf<String?>(null) }
    var busy by remember { mutableStateOf(false) }

    fun write() {
        val said = sentence.trim().take(SENTENCE_MOST)
        if (said.isEmpty() || busy) return
        form = null
        failure = null
        busy = true
        activity.graph.tell {
            askOnce(PageCommands.writeFrom(what, said)) { reply ->
                busy = false
                form = reply.body["filledForm"] as? JsonObject
                failure = w.refusal[reply.reason] ?: reply.error
            }
        }
    }
    Card {
        Field(sentence, { sentence = it }, hint, Modifier.fillMaxWidth(), onDone = ::write)
        Button(if (busy) pages.write_title else pages.write_label, ::write, enabled = !busy && sentence.isNotBlank())
        failure?.let { Say(it, color = colors.red) }
        val filled = form ?: return@Card
        val shown = told(filled) ?: return@Card
        val bot = state.agent(shown.agentId)
        Faced(bot, 36.dp) {
            Say(shown.does, weight = FontWeight.SemiBold)
            Say("${bot.name} · ${shown.line}", size = LetterSizes.s13, color = colors.muted)
        }
        Say(pages.write_before, size = LetterSizes.s13, color = colors.muted)
        Button(pages.write_use, {
            use(filled)
            form = null
            sentence = ""
        })
    }
}
