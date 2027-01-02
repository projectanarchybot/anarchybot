// The folder of notes the bots read where it is and the keys they use without seeing them
// (web/src/ties/NotesCard.svelte, settings/VaultCard.svelte and SecretDialog.svelte).
package anarchy.app.screens

import anarchy.app.MainActivity
import anarchy.app.ui.Button
import anarchy.app.ui.Confirm
import anarchy.app.ui.Entry
import anarchy.app.ui.IconButton
import anarchy.app.ui.Look
import anarchy.app.ui.Say
import anarchy.app.ui.Sheet
import anarchy.app.ui.Submit
import anarchy.shared.contract.KeptCommands
import anarchy.shared.contract.NotesFolder
import anarchy.shared.contract.Secret
import anarchy.shared.contract.ServerSettings
import anarchy.shared.generated.Icons
import anarchy.shared.generated.LetterSizes
import anarchy.shared.look.LocalColors
import anarchy.shared.look.LocalWords
import anarchy.shared.look.pageWords
import anarchy.shared.state.TeamState
import android.icu.text.ListFormatter
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import java.util.Locale
import java.util.UUID

private const val SECRET_NAME_MOST = 40

@Composable
internal fun NotesCard(activity: MainActivity) {
    val w = LocalWords.current
    val pages = pageWords()
    val serializer = NotesFolder.serializer()
    val held = told(activity, KeptCommands.notesFolder(), "notesFolder", serializer)

    fun use(folder: String?) {
        held.answer.failure = ""
        held.answer.ask(activity, w, KeptCommands.setNotesFolder(folder), "notesFolder", serializer)
    }

    TitledCard(Icons.fileText, "yellow", pages.settingsPage_groups["notas"].orEmpty()) {
        val notes = held.value ?: return@TitledCard
        Failure(held.answer.failure)
        val folder = notes.folder
        if (folder != null) {
            val detail = if (notes.readable) pages.ties_notes_count(notes.notes) else pages.ties_notes_unreadable
            Entry(folder, detail, wrong = !notes.readable)
            Button(pages.ties_notes_remove, { use(null) }, Modifier.fillMaxWidth())
        } else {
            Say(pages.ties_notes_help, size = LetterSizes.s13, color = LocalColors.current.muted)
            notes.found.forEach { one ->
                Entry(one.trimEnd('/', '\\').substringAfterLast('/').substringAfterLast('\\'), one) {
                    Button(pages.ties_notes_use, { use(one) }, Modifier.described("${pages.ties_notes_use}: $one"))
                }
            }
        }
    }
}

@Composable
internal fun VaultCard(
    activity: MainActivity,
    state: TeamState,
) {
    val w = LocalWords.current
    val pages = pageWords()
    val secrets = state.readAs("settings", ServerSettings.serializer())?.secrets.orEmpty()
    // Empty: nothing open; `new`: one more; an id: that one is changed.
    var editing by remember { mutableStateOf("") }

    TitledCard(Icons.key, "violet", pages.settingsPage_groups["cofre"].orEmpty(), {
        IconButton(Icons.plus, pages.vault_add, { editing = "new" }, size = 44.dp, fill = LocalColors.current.field)
    }) {
        val language = Locale.forLanguageTag(w.language)
        secrets.forEach { secret ->
            val users = state.bots.filter { it.id in secret.agentIds }.map { it.name }
            val use = if (users.isEmpty()) pages.vault_unused else pages.vault_usedBy(ListFormatter.getInstance(language).format(users))
            Entry(secret.name, use, { editing = secret.id }) {
                Say("•••• ${secret.end}", size = LetterSizes.s13, color = LocalColors.current.muted)
            }
        }
        Say(pages.vault_note, size = LetterSizes.s13, color = LocalColors.current.muted)
        if (editing.isNotEmpty()) SecretSheet(activity, state, secrets.find { it.id == editing }) { editing = "" }
    }
}

@Composable
private fun SecretSheet(
    activity: MainActivity,
    state: TeamState,
    secret: Secret?,
    onClose: () -> Unit,
) {
    val pages = pageWords()
    var name by remember { mutableStateOf(secret?.name.orEmpty()) }
    // Lives only while the sheet is open.
    var value by remember { mutableStateOf("") }
    var agentIds by remember { mutableStateOf(secret?.agentIds.orEmpty()) }
    var failure by remember { mutableStateOf("") }
    var sent by remember { mutableStateOf(false) }
    var removing by remember { mutableStateOf(false) }

    fun ask(command: anarchy.shared.contract.Command) {
        sent = true
        failure = ""
        activity.changeSettings(command, {
            failure = it
            sent = false
        }, onClose)
    }

    Secret(activity)
    Sheet(if (secret == null) pages.vault_add else pages.vault_change, onClose) {
        Failure(failure)
        Labelled(pages.form_name, name, { name = it.take(SECRET_NAME_MOST) })
        val label = if (secret == null) pages.vault_value else pages.vault_newValue
        Labelled(label, value, { value = it }, if (secret == null) "" else pages.keepEmpty, KeyboardType.Password, true)
        WhoMayUse(pages.vault_who, state, agentIds) { agentIds = it }
        if (secret != null) Button(pages.vault_remove, { removing = true }, look = Look.Danger, enabled = !sent)
        val ready = name.isNotBlank() && (secret != null || value.isNotEmpty())
        Submit(pages.form_save, {
            val id = secret?.id ?: UUID.randomUUID().toString()
            ask(KeptCommands.putSecret(id, name.trim(), value.ifEmpty { null }, agentIds))
        }, enabled = ready && !sent)
    }
    if (removing && secret != null) {
        Confirm(Icons.trash, pages.vault_removeTitle(secret.name), pages.vault_removeText, pages.vault_remove, {
            ask(KeptCommands.removeSecret(secret.id))
        }, { removing = false })
    }
}
