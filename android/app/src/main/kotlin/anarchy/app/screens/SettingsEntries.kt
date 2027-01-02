// Who entered, from where, and what was refused (web/src/settings/EntriesCard.svelte).
package anarchy.app.screens

import anarchy.app.MainActivity
import anarchy.app.graph
import anarchy.app.ui.Button
import anarchy.app.ui.Confirm
import anarchy.app.ui.Entry
import anarchy.app.ui.Say
import anarchy.app.ui.whenOf
import anarchy.shared.contract.EntryLine
import anarchy.shared.contract.UpkeepCommands
import anarchy.shared.generated.Icons
import anarchy.shared.generated.LetterSizes
import anarchy.shared.generated.PageWords
import anarchy.shared.look.LocalColors
import anarchy.shared.look.LocalWords
import anarchy.shared.look.pageWords
import anarchy.shared.state.TeamState
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import kotlinx.serialization.builtins.ListSerializer

/** The newest ones are on the screen; the file that is saved has them all. */
private const val SHOWN = 6

private fun lookOf(kind: String) =
    when (kind) {
        "entered", "invited" -> Icons.user to "blue"
        "wrongCode", "refused" -> Icons.triangleAlert to "orange"
        "codeChanged" -> Icons.key to "yellow"
        else -> Icons.users to "violet"
    }

private fun enteredTitle(
    pages: PageWords,
    state: TeamState,
    line: EntryLine,
): String {
    val name = state.otherPerson(line.personId).orEmpty()
    return when (line.kind) {
        "wrongCode" -> pages.record_wrongCode(line.times)
        "refused" -> pages.record_refused
        "invited" -> pages.record_invited(name)
        "codeChanged" -> pages.record_codeChanged(name)
        "role" -> pages.record_role(name)
        "leaving" -> pages.record_leaving(name)
        "staying" -> pages.record_staying(name)
        "sentAway" -> pages.record_sentAway(name)
        else -> pages.record_entered(name)
    }
}

private fun enteredDetail(
    pages: PageWords,
    state: TeamState,
    line: EntryLine,
    seen: String,
): String {
    val place =
        when (line.place) {
            "here" -> pages.record_place_here
            "home" -> pages.record_place_home
            "away" -> pages.record_place_away
            else -> ""
        }
    // One who did it to themselves is named once, in the title.
    val by =
        line.by
            ?.takeIf { it != line.personId }
            ?.let { state.otherPerson(it) }
            ?.let { pages.record_by(it) }
    return listOfNotNull(seen, line.device, place, by).filter { it.isNotEmpty() }.joinToString(", ")
}

private fun quoted(cell: String) = "\"${cell.replace("\"", "\"\"")}\""

@Composable
internal fun EntriesCard(
    activity: MainActivity,
    state: TeamState,
) {
    val w = LocalWords.current
    val pages = pageWords()
    val colors = LocalColors.current
    val serializer = ListSerializer(EntryLine.serializer())
    val held = told(activity, UpkeepCommands.entries(), "entries", serializer)
    // The line said not to be who it claims, while that is confirmed.
    var doubted by remember { mutableStateOf<EntryLine?>(null) }
    var file by remember { mutableStateOf("") }
    var unsaved by remember { mutableStateOf("") }
    val lost = w.app_notSaved
    val save =
        rememberLauncherForActivityResult(ActivityResultContracts.CreateDocument("text/csv")) { uri ->
            val text = file
            if (uri != null) {
                activity.graph.tell {
                    val saved =
                        runCatching { activity.contentResolver.openOutputStream(uri)?.use { it.write(text.encodeToByteArray()) } }
                    unsaved = if (saved.isSuccess) "" else lost
                }
            }
        }

    TitledCard(Icons.shield, "green", pages.settingsPage_groups["registro"].orEmpty()) {
        val entries = held.value ?: return@TitledCard
        Failure(held.answer.failure.ifEmpty { unsaved })
        entries.take(SHOWN).forEach { line ->
            val (art, tone) = lookOf(line.kind)
            val detail = enteredDetail(pages, state, line, whenOf(line.at))
            val doubt: (() -> Unit)? = if (line.open) ({ doubted = line }) else null
            Entry(enteredTitle(pages, state, line), detail, doubt, lead = { Tile(art, tone) })
        }
        if (entries.isEmpty()) {
            Say(pages.record_none, size = LetterSizes.s13, color = colors.muted)
        } else {
            val rows = entries.map { "${quoted(enteredTitle(pages, state, it))},${quoted(enteredDetail(pages, state, it, whenOf(it.at)))}" }
            Button(pages.record_download, {
                file = rows.joinToString("\n")
                save.launch(pages.record_file)
            }, Modifier.fillMaxWidth())
        }
        Say(pages.record_kept, size = LetterSizes.s13, color = colors.muted)
        doubted?.let { line ->
            val owner = if (state.owns && line.personId == state.me) "\n\n${pages.record_notMeOwner}" else ""
            val said = "${enteredTitle(pages, state, line)}\n${enteredDetail(pages, state, line, whenOf(line.at))}"
            val text = "$said\n\n${pages.record_notMeText}$owner"
            Confirm(Icons.triangleAlert, pages.record_notMeTitle, text, pages.record_notMe, {
                held.answer.failure = ""
                held.answer.ask(activity, w, UpkeepCommands.disownEntry(line.id), "entries", serializer)
            }, { doubted = null })
        }
    }
}
