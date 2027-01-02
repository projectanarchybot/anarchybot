// Telling another app when something of the person ends, and the last times it was told
// (web/src/ties/TellCard.svelte and TellDialog.svelte).
package anarchy.app.screens

import anarchy.app.MainActivity
import anarchy.app.ui.Button
import anarchy.app.ui.Confirm
import anarchy.app.ui.Entry
import anarchy.app.ui.Field
import anarchy.app.ui.LinkRow
import anarchy.app.ui.Look
import anarchy.app.ui.Say
import anarchy.app.ui.Sheet
import anarchy.app.ui.Submit
import anarchy.app.ui.Switch
import anarchy.app.ui.writtenAt
import anarchy.shared.contract.Command
import anarchy.shared.contract.MineCommands
import anarchy.shared.contract.Tell
import anarchy.shared.contract.TellCall
import anarchy.shared.generated.Icons
import anarchy.shared.generated.LetterSizes
import anarchy.shared.generated.PageWords
import anarchy.shared.look.LocalColors
import anarchy.shared.look.LocalWords
import anarchy.shared.look.pageWords
import android.content.ClipData
import android.content.ClipboardManager
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.text.input.KeyboardType

private fun PageWords.calls(call: TellCall) =
    listOfNotNull(ties_tell_results[call.result], ties_tell_states[call.state]).joinToString(" · ")

/** A line among the channels, which opens what is told and the last times. */
@Composable
internal fun TellRow(activity: MainActivity) {
    val w = LocalWords.current
    val pages = pageWords()
    val told = told(activity, MineCommands.tell(), "tell", Tell.serializer())
    var open by rememberSaveable { mutableStateOf(false) }
    var editing by rememberSaveable { mutableStateOf(false) }
    val tell = told.value ?: return
    val name = pages.settingsPage_groups["sistema"].orEmpty()
    val stands = tell.telling?.let { pages.ties_tell_to(it.host) } ?: pages.notices_notConnected
    LinkRow(name, stands, { open = true }, Modifier.testTag("otherApp"))

    fun ask(command: Command) {
        told.answer.failure = ""
        told.answer.ask(activity, w, command, "tell", Tell.serializer())
    }
    if (open) {
        Sheet(name, { open = false }) {
            Failure(told.answer.failure)
            TellStands(tell, { editing = true }, ::ask)
            Button(w.close, { open = false }, Modifier.fillMaxWidth(), Look.Quiet)
        }
    }
    if (editing) TellSheet(activity, tell, { told.answer.value = it }) { editing = false }
}

/** What is told and where, and the last times it was. */
@Composable
private fun TellStands(
    tell: Tell,
    setUp: () -> Unit,
    ask: (Command) -> Unit,
) {
    val pages = pageWords()
    val colors = LocalColors.current
    val telling = tell.telling
    if (telling == null) {
        Say(pages.ties_tell_help, size = LetterSizes.s13, color = colors.muted)
    } else {
        val of =
            listOfNotNull(
                pages.ties_tell_of_routines.takeIf { telling.routines },
                pages.ties_tell_of_flows.takeIf { telling.flows },
                pages.ties_tell_of_requests.takeIf { telling.requests },
            ).joinToString(", ")
        Entry(pages.ties_tell_to(telling.host), of)
    }
    Button(pages.ties_tell_setUp, setUp, Modifier.fillMaxWidth().testTag("setUpTell"))
    if (telling == null) return
    Say(pages.ties_tell_calls, size = LetterSizes.s13, color = colors.muted)
    if (tell.calls.isEmpty()) Say(pages.ties_tell_none, size = LetterSizes.s13, color = colors.muted)
    tell.calls.forEach { call ->
        val title = "${pages.ties_tell_kinds[call.kind].orEmpty()}: ${call.name}"
        Entry(title, "${pages.calls(call)} · ${writtenAt(call.at)}", wrong = call.state == "failed", end = {
            if (call.state != "waiting") {
                Button(
                    pages.ties_tell_again,
                    { ask(MineCommands.sendTellAgain(call.id)) },
                    Modifier.described("${pages.ties_tell_again}: ${call.name}"),
                    height = BUTTON,
                )
            }
        })
    }
}

@Composable
private fun TellSheet(
    activity: MainActivity,
    tell: Tell,
    told: (Tell) -> Unit,
    onClose: () -> Unit,
) {
    val w = LocalWords.current
    val pages = pageWords()
    val colors = LocalColors.current
    val answer = remember { Answer<Tell>() }
    var link by rememberSaveable { mutableStateOf("") }
    val kept = tell.telling
    var routines by rememberSaveable { mutableStateOf(kept?.routines ?: true) }
    var flows by rememberSaveable { mutableStateOf(kept?.flows ?: true) }
    var requests by rememberSaveable { mutableStateOf(kept?.requests ?: true) }
    var stopping by rememberSaveable { mutableStateOf(false) }
    // Shown the one time it comes, and never written down with the screen.
    val key = answer.value?.key
    if (key != null) Secret(activity)

    fun send(
        command: Command,
        close: Boolean,
    ) {
        answer.failure = ""
        answer.ask(activity, w, command, "tell", Tell.serializer()) {
            told(it)
            if (close && it.key == null) onClose()
        }
    }

    fun save(newKey: Boolean) = send(MineCommands.putTell(link.trim().ifEmpty { null }, routines, flows, requests, newKey), close = true)

    Sheet(pages.ties_tell_title, onClose) {
        Failure(answer.failure)
        if (key != null) {
            Say(pages.ties_tell_key)
            Say(key)
            Say(pages.ties_tell_keyHelp, size = LetterSizes.s13, color = colors.muted)
            Button(pages.people_copy, {
                val board = activity.getSystemService(ClipboardManager::class.java)
                board.setPrimaryClip(ClipData.newPlainText(pages.ties_tell_key, key))
            }, Modifier.fillMaxWidth())
            Button(w.close, onClose, Modifier.fillMaxWidth(), Look.Quiet)
            return@Sheet
        }
        Say(pages.ties_tell_help, size = LetterSizes.s13, color = colors.muted)
        Field(
            link,
            { link = it },
            if (kept == null) pages.ties_tell_link else pages.ties_tell_keep,
            Modifier.testTag("tellLink"),
            keyboard = KeyboardType.Uri,
            boxed = true,
            label = pages.ties_tell_link,
        )
        Switch(pages.ties_tell_of_routines, routines) { routines = it }
        Switch(pages.ties_tell_of_flows, flows) { flows = it }
        Switch(pages.ties_tell_of_requests, requests) { requests = it }
        Submit(w.form_save, { save(false) }, enabled = kept != null || link.isNotBlank())
        if (kept != null) {
            Button(pages.ties_tell_newKey, { save(true) }, Modifier.fillMaxWidth(), Look.Quiet)
            Button(pages.ties_tell_stop, { stopping = true }, Modifier.fillMaxWidth(), Look.Danger)
        }
        Button(w.cancel, onClose, Modifier.fillMaxWidth(), Look.Quiet)
    }
    if (stopping) {
        Confirm(Icons.trash, pages.ties_tell_stopTitle, pages.ties_tell_stopText, pages.ties_tell_stop, {
            send(MineCommands.removeTell(), close = true)
        }, { stopping = false })
    }
}
