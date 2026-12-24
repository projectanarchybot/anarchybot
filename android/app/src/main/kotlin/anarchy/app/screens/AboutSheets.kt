// The two sheets of the page "about": correcting a sentence, and bringing what another assistant knew.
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
import anarchy.app.ui.Switch
import anarchy.shared.contract.Fact
import anarchy.shared.contract.MemoryOverview
import anarchy.shared.contract.PageCommands
import anarchy.shared.generated.LetterSizes
import anarchy.shared.look.LocalColors
import anarchy.shared.look.LocalWords
import anarchy.shared.look.pageWords
import anarchy.shared.state.PageQuestions
import anarchy.shared.state.TeamState
import anarchy.shared.state.answered
import anarchy.shared.things.monthSaid
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.intOrNull
import java.time.LocalDate

/** How many characters all the pinned sentences may take together (`PIN_ROOM` of the web). */
private const val PIN_ROOM = 600
private const val SENTENCE_MOST = 2_000
private const val PASTE_MOST = 100_000

/** How many are shown before asking for the rest. */
private const val AT_FIRST = 4

private val SUBJECTS = listOf("family", "way", "home", "work", "health", "money", "other")

@Composable
fun CorrectSheet(
    activity: MainActivity,
    fact: Fact,
    known: List<Fact>,
    forget: () -> Unit,
    onClose: () -> Unit,
) {
    val w = LocalWords.current
    val pages = pageWords()
    val colors = LocalColors.current
    var text by rememberSaveable { mutableStateOf(fact.text) }
    var subject by rememberSaveable { mutableStateOf(fact.subject) }
    var pinned by rememberSaveable { mutableStateOf(fact.pinned) }
    val taken = known.filter { it.pinned && it.id != fact.id }.sumOf { it.text.length }
    val room = (PIN_ROOM - taken - if (pinned) text.trim().length else 0).coerceAtLeast(0)

    fun save() {
        val sentence = text.trim()
        activity.graph.tell {
            // What is let go first makes room, and what is kept is measured as corrected.
            if (!pinned && fact.pinned) write(PageCommands.pinFact(fact.id, false))
            if (sentence != fact.text || subject != fact.subject) write(PageCommands.correctFact(fact.id, sentence, subject))
            if (pinned && !fact.pinned) write(PageCommands.pinFact(fact.id, true))
        }
        onClose()
    }

    Sheet(pages.about_correct, onClose) {
        Label(pages.about_sentence)
        Field(text, { text = it.take(SENTENCE_MOST) }, pages.about_sentence, Modifier.testTag("factText"), lines = 3)
        Label(pages.about_subject)
        SUBJECTS.forEach { one -> Option(pages.subject(one), one == subject, { subject = one }) }
        Switch(pages.about_remember, pinned, pages.about_room(room.toString())) { pinned = it }
        fact.former?.let {
            val today = LocalDate.now()
            Say(pages.about_was(it.text), weight = FontWeight.SemiBold)
            Say(
                pages.about_between(w.monthSaid(it.since, today), w.monthSaid(it.until, today)),
                size = LetterSizes.s13,
                color = colors.muted,
            )
        }
        Submit(w.form_save, ::save, Modifier.testTag("saveFact"), enabled = text.isNotBlank())
        Button(
            pages.about_forget,
            {
                forget()
                onClose()
            },
            Modifier.fillMaxWidth(),
            Look.Quiet,
        )
    }
}

@Composable
fun ImportSheet(
    activity: MainActivity,
    state: TeamState,
    onClose: () -> Unit,
) {
    val pages = pageWords()
    val colors = LocalColors.current
    var pasted by rememberSaveable { mutableStateOf("") }
    var reading by rememberSaveable { mutableStateOf(false) }
    var nothing by rememberSaveable { mutableStateOf(false) }
    var all by rememberSaveable { mutableStateOf(false) }
    var left by rememberSaveable { mutableStateOf<List<String>>(ArrayList()) }
    val overview = state.readAs(PageQuestions.memory.name, MemoryOverview.serializer())
    // What was read and waits for a yes, whether now or before the page was left.
    val waiting =
        overview
            ?.proposals
            .orEmpty()
            .answered(state.writes)
            .filter { it.origin == "imported" }
    val reviewing = waiting.isNotEmpty()

    fun read() {
        nothing = false
        reading = true
        val text = pasted
        activity.graph.tell {
            ask(PageCommands.importMemory(text)) { reply ->
                reading = false
                nothing = (reply.body["imported"] as? JsonPrimitive)?.intOrNull == 0
                read(PageQuestions.memory)
            }
        }
    }

    fun keep() {
        val refused = waiting.filter { it.id in left }
        activity.graph.tell {
            refused.forEach { write(PageCommands.answerProposal(it.id, false)) }
            write(PageCommands.answerImports(true))
        }
        onClose()
    }

    // Giving up the review lets go of all that was read.
    fun giveUp() {
        if (reviewing) activity.graph.tell { write(PageCommands.answerImports(false)) }
        onClose()
    }

    Sheet(if (reviewing) pages.about_whatCame else pages.about_bring, ::giveUp) {
        if (reviewing) {
            Say(pages.about_found(waiting.size), size = LetterSizes.s13, color = colors.muted)
            (if (all) waiting else waiting.take(AT_FIRST)).forEach { one ->
                Switch(one.text, one.id !in left, pages.subject(one.subject)) { on ->
                    left = ArrayList(if (on) left - one.id else left + one.id)
                }
            }
            if (!all && waiting.size > AT_FIRST) {
                Button(pages.about_others(waiting.size - AT_FIRST), { all = true }, look = Look.Quiet, height = 44.dp)
            }
            Submit(pages.about_keepCount(waiting.count { it.id !in left }), ::keep)
        } else {
            Label(pages.about_paste)
            Field(pasted, { pasted = it.take(PASTE_MOST) }, pages.about_paste, Modifier.testTag("pasted"), lines = 6)
            Say(pages.about_pasteHint, size = LetterSizes.s13, color = colors.muted)
            if (nothing) Say(pages.about_nothingCame, size = LetterSizes.s13, color = colors.muted)
            if (reading) Say(pages.about_reading, size = LetterSizes.s13, color = colors.muted)
            Submit(pages.about_read, ::read, Modifier.testTag("readPasted"), enabled = pasted.isNotBlank() && !reading)
        }
    }
}
