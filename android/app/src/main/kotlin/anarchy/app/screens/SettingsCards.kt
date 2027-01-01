// The cards of the settings that are of the server: the limit of everybody, the devices that are in
// and the way to the people (web/src/settings).
package anarchy.app.screens

import anarchy.app.MainActivity
import anarchy.app.graph
import anarchy.app.ui.Button
import anarchy.app.ui.Card
import anarchy.app.ui.Confirm
import anarchy.app.ui.Field
import anarchy.app.ui.Say
import anarchy.app.ui.Sheet
import anarchy.app.ui.Submit
import anarchy.app.ui.Tag
import anarchy.app.ui.Title
import anarchy.app.ui.whenOf
import anarchy.shared.contract.Command
import anarchy.shared.contract.Device
import anarchy.shared.contract.ServerSettings
import anarchy.shared.contract.SettingsCommands
import anarchy.shared.generated.Icons
import anarchy.shared.generated.LetterSizes
import anarchy.shared.look.LocalColors
import anarchy.shared.look.LocalWords
import anarchy.shared.look.pageWords
import anarchy.shared.state.PageQuestions
import anarchy.shared.state.TeamState
import anarchy.shared.things.dollars
import anarchy.shared.things.readNumber
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.saveable.rememberSaveableStateHolder
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.jsonPrimitive

/**
 * Asks the server for a change it has to take now, so nothing is kept to be sent later: `done` is
 * told the answer, and `refused` why it did not take it.
 */
internal fun MainActivity.change(
    command: Command,
    refused: (String) -> Unit,
    done: (String) -> Unit = {},
) {
    val words = graph.words()
    graph.tell {
        askOnce(command) { reply ->
            val error = reply.error
            if (error != null) {
                refused(words.refusal[reply.reason] ?: error)
            } else {
                // A new link comes in a field of its own.
                val link =
                    reply.body["link"]
                        ?.jsonPrimitive
                        ?.contentOrNull
                done(link.orEmpty())
            }
        }
    }
}

@Composable
internal fun ServerCards(
    activity: MainActivity,
    state: TeamState,
    way: Way,
) {
    val pages = pageWords()
    // Coming in again makes a new session, which is asked too; what was open in the card stays.
    LaunchedEffect(activity.graph.session) { activity.graph.tell { read(PageQuestions.settings) } }
    val care = rememberSaveableStateHolder()
    val settings = state.readAs("settings", ServerSettings.serializer())
    if (settings != null) {
        if (state.owns) {
            care.SaveableStateProvider(state.workspace?.serverName.orEmpty()) { ServerCareCard(activity, state, settings) }
        }
        if (state.owns) AccountsCard(activity, settings)
        if (state.owns) LimitCard(activity, state, settings)
        DevicesCard(activity, state, settings.sessions)
    }
    if (state.owns && state.workspace?.voice == "on") VoiceCard(activity)
    // Who only looks divides nothing and takes care of nobody.
    if (state.participates) {
        Button(pages.settingsPage_groups["pessoas"].orEmpty(), { way.go(Place.Page("pessoas")) }, Modifier.fillMaxWidth().testTag("people"))
    }
}

@Composable
private fun LimitCard(
    activity: MainActivity,
    state: TeamState,
    settings: ServerSettings,
) {
    val w = LocalWords.current
    val pages = pageWords()
    val colors = LocalColors.current
    val name = pages.settingsPage_groups["limite"].orEmpty()
    var changing by rememberSaveable { mutableStateOf(false) }
    val spend = state.workspace?.spend
    Card {
        Title(name, size = LetterSizes.s16)
        val used = money(pages, w.language, spend?.usedUsd ?: 0.0, spend?.estimated == true)
        Title(used, size = LetterSizes.s28)
        val limit = settings.limitUsd?.let { pages.outOf(dollars(it, w.language)) } ?: pages.form_noLimit
        Say(limit, size = LetterSizes.s13, color = colors.muted)
        Say(pages.settingsPage_atLimit, size = LetterSizes.s13, color = colors.muted)
        Button(pages.settingsPage_changeLimit, { changing = true }, Modifier.fillMaxWidth().testTag("changeLimit"))
    }
    if (changing) LimitSheet(activity, name, settings) { changing = false }
}

@Composable
private fun LimitSheet(
    activity: MainActivity,
    name: String,
    settings: ServerSettings,
    onClose: () -> Unit,
) {
    val w = LocalWords.current
    val pages = pageWords()

    fun written(amount: Double?) = amount?.let { if (it % 1.0 == 0.0) it.toLong().toString() else it.toString() }.orEmpty()

    fun read(typed: String) = readNumber(typed)?.toDouble()?.takeIf { it >= 0 }

    fun valid(typed: String) = typed.isBlank() || read(typed) != null

    var month by rememberSaveable { mutableStateOf(written(settings.limitUsd)) }
    var day by rememberSaveable { mutableStateOf(written(settings.dayLimitUsd)) }
    var failure by rememberSaveable { mutableStateOf("") }
    Sheet(name, onClose) {
        Failure(failure)
        Say(pages.settingsPage_limitInDollars)
        Field(month, { month = it }, pages.settingsPage_limitInDollars, Modifier.testTag("monthLimit"), keyboard = KeyboardType.Decimal)
        Say(pages.settingsPage_dayLimitInDollars)
        Field(day, { day = it }, pages.settingsPage_dayLimitInDollars, keyboard = KeyboardType.Decimal)
        Say(pages.settingsPage_emptyIsNoLimit, size = LetterSizes.s13, color = LocalColors.current.muted)
        Submit(
            w.form_save,
            {
                activity.change(SettingsCommands.setLimit(read(month)), { failure = it }) {
                    activity.change(SettingsCommands.setDayLimit(read(day)), { failure = it }) {
                        activity.graph.tell { read(PageQuestions.settings) }
                        onClose()
                    }
                }
            },
            Modifier.testTag("saveLimit"),
            enabled = valid(month) && valid(day),
        )
    }
}

@Composable
private fun DevicesCard(
    activity: MainActivity,
    state: TeamState,
    devices: List<Device>,
) {
    val w = LocalWords.current
    val pages = pageWords()
    val colors = LocalColors.current
    var ending by rememberSaveable(stateSaver = wired(Device.serializer())) { mutableStateOf<Device?>(null) }
    var replacing by rememberSaveable { mutableStateOf(false) }
    // Said once it is done, and gone with the screen.
    var ended by remember { mutableStateOf(false) }
    var failure by rememberSaveable { mutableStateOf("") }
    Card {
        Title(pages.settingsPage_groups["acesso"].orEmpty(), size = LetterSizes.s16)
        Failure(failure)
        devices.forEach { device ->
            val whose =
                state.workspace
                    ?.people
                    ?.find { it.id == device.by && it.id != state.workspace?.me?.id }
                    ?.name
            Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(12.dp), Alignment.CenterVertically) {
                Column(Modifier.weight(1f)) {
                    Say(if (whose.isNullOrEmpty()) device.name else "$whose, ${device.name}", weight = FontWeight.Medium)
                    Say(if (device.current) pages.access_now else whenOf(device.at), size = LetterSizes.s13, color = colors.muted)
                }
                if (device.current) {
                    Tag(w.you, "blue")
                } else {
                    Button(pages.access_end, { ending = device }, height = 44.dp)
                }
            }
        }
        if (state.owns) {
            Button(pages.access_endLink, { replacing = true }, Modifier.fillMaxWidth())
            if (ended) Say(pages.access_linkEnded, size = LetterSizes.s13, color = colors.muted)
        }
    }
    ending?.let { device ->
        Confirm(Icons.trash, pages.access_endTitle(device.name), pages.access_endText, pages.access_end, {
            ending = null
            activity.change(SettingsCommands.endSession(device.id), { failure = it }) {
                activity.graph.tell { read(PageQuestions.settings) }
            }
        }, { ending = null })
    }
    if (replacing) {
        Confirm(Icons.trash, pages.access_endLinkTitle, pages.access_endLinkText, pages.access_endLink, {
            replacing = false
            activity.change(SettingsCommands.endLink(), { failure = it }) { ended = true }
        }, { replacing = false })
    }
}

/** Takes the voice off the server; it is put there where the person first speaks. */
@Composable
private fun VoiceCard(activity: MainActivity) {
    val w = LocalWords.current
    var failure by rememberSaveable { mutableStateOf("") }
    Card {
        Title(pageWords().settingsPage_groups["voz"].orEmpty(), size = LetterSizes.s16)
        Say(w.voice_on, color = LocalColors.current.muted)
        Failure(failure)
        Button(w.voice_remove, { activity.change(SettingsCommands.removeVoice(), { failure = it }) }, Modifier.fillMaxWidth())
    }
}
