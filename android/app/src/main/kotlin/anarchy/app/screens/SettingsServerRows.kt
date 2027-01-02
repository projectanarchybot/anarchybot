// The server as the drawing has it: its name, the program and one row for each of the rest, which opens
// what solves it (web/src/settings/sections/Servidor.svelte).
package anarchy.app.screens

import anarchy.app.MainActivity
import anarchy.app.graph
import anarchy.app.ui.Button
import anarchy.app.ui.Card
import anarchy.app.ui.Entry
import anarchy.app.ui.Field
import anarchy.app.ui.LinkRow
import anarchy.app.ui.Look
import anarchy.app.ui.Option
import anarchy.app.ui.Say
import anarchy.app.ui.Sheet
import anarchy.app.ui.Submit
import anarchy.app.ui.Switch
import anarchy.app.ui.Title
import anarchy.app.ui.writtenAt
import anarchy.shared.contract.CareAlone
import anarchy.shared.contract.CareCommands
import anarchy.shared.contract.Checkup
import anarchy.shared.contract.Command
import anarchy.shared.contract.Commands
import anarchy.shared.contract.General
import anarchy.shared.contract.Leaving
import anarchy.shared.contract.MineCommands
import anarchy.shared.contract.ServerProgram
import anarchy.shared.contract.ServerSettings
import anarchy.shared.contract.Space
import anarchy.shared.contract.ToolsInDay
import anarchy.shared.generated.Icons
import anarchy.shared.generated.LetterSizes
import anarchy.shared.look.Icon
import anarchy.shared.look.LocalColors
import anarchy.shared.look.LocalWords
import anarchy.shared.look.pageWords
import anarchy.shared.state.PageQuestions
import anarchy.shared.state.TeamState
import anarchy.shared.things.clockName
import anarchy.shared.things.fileSize
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.delay
import java.text.NumberFormat
import java.time.ZoneId
import java.util.Locale
import java.util.TimeZone

/** How the program fares is asked again this often, only while it is busy with itself. */
private const val BUSY_MS = 1_000L
private const val GIGA = 1e9
private const val NAME_MOST = 40

private enum class ServerSheet { Rename, Backup, Space, Zone, Diagnosis, Rest, Alone, Old, Happened, Remove }

/** Where the server is by its clock, as people call it. */
private fun zoneSaid(
    zone: String?,
    language: String,
): String {
    val at = TimeZone.getTimeZone(zone ?: ZoneId.systemDefault().id)
    return clockName(at.getDisplayName(false, TimeZone.LONG, Locale.forLanguageTag(language)))
}

@Composable
internal fun ServerRows(
    activity: MainActivity,
    state: TeamState,
    settings: ServerSettings,
) {
    val w = LocalWords.current
    val pages = pageWords()
    val checkup = remember { Answer<Checkup>() }
    val space = remember { Answer<Space>() }
    val general = remember { Answer<General>() }
    var opened by rememberSaveable { mutableStateOf<ServerSheet?>(null) }

    fun measure(command: Command) = space.ask(activity, w, command, "care", Space.serializer())

    fun program(command: Command) {
        general.failure = ""
        general.ask(activity, w, command, "general", General.serializer())
    }

    fun look() {
        checkup.ask(activity, w, Commands.checkup(), "care", Checkup.serializer())
        measure(CareCommands.space())
    }
    LaunchedEffect(Unit) {
        look()
        program(CareCommands.general())
    }
    val now = general.value?.program
    LaunchedEffect(now?.busy) {
        while (now?.busy != null) {
            delay(BUSY_MS)
            program(CareCommands.general())
        }
    }

    val problems = checkup.value?.problems
    ServerHead(state, problems?.isNotEmpty() == true) { opened = ServerSheet.Rename }
    Failure(general.failure.ifEmpty { space.failure })
    if (now != null) ProgramCard(state, general.value, now, ::program)
    val backup = settings.backup
    val copied =
        when {
            backup == null -> pages.settingsPage_loading
            backup.failed -> pages.backup_failed
            else -> backup.at?.let { writtenAt(it) } ?: pages.backup_none
        }
    val room = space.value
    val used =
        room?.let {
            val number = NumberFormat.getNumberInstance(Locale.forLanguageTag(w.language)).apply { maximumFractionDigits = 1 }
            "${number.format(it.used / GIGA)} ${pages.outOf(w.fileSize(it.total))}"
        } ?: pages.settingsPage_loading
    val time = general.value?.time
    val zone =
        time?.fixed?.replace('_', ' ')
            ?: time?.let { "${pages.settingsPage_server_automatic}, ${zoneSaid(it.zone, w.language)}" }
            ?: pages.settingsPage_loading
    val checked =
        when {
            problems == null -> pages.settingsPage_loading
            problems.isEmpty() -> pages.settingsPage_server_checkedToday
            else -> pages.care_server_attention
        }
    Card(padding = 12.dp, spacing = 4.dp) {
        LinkRow(pages.settingsPage_groups["backup"].orEmpty(), copied, { opened = ServerSheet.Backup }, Modifier.testTag("serverBackup"))
        LinkRow(pages.settingsPage_server_storage, used, { opened = ServerSheet.Space }, Modifier.testTag("serverSpace"))
        LinkRow(pages.settingsPage_server_zone, zone, { opened = ServerSheet.Zone }, Modifier.testTag("serverZone"))
        LinkRow(pages.settingsPage_server_diagnosis, checked, { opened = ServerSheet.Diagnosis }, Modifier.testTag("serverDiagnosis"))
        LinkRow(pages.settingsPage_server_rest, "", { opened = ServerSheet.Rest }, Modifier.testTag("serverRest"))
    }

    val close = { opened = null }
    when (opened) {
        ServerSheet.Rename -> RenameSheet(state, close) { program(CareCommands.setServerName(it)) }
        ServerSheet.Backup -> BackupRowSheet(activity, settings, copied, close)
        ServerSheet.Space ->
            Sheet(pages.settingsPage_server_storage, close) {
                Failure(space.failure)
                Say(used)
                if (room != null && room.cleanable > 0) {
                    val free = w.fileSize((room.total - room.used).coerceAtLeast(0))
                    Say(pages.care_server_freeAndCleanable(free, w.fileSize(room.cleanable)))
                    Button(pages.care_server_clean, { measure(CareCommands.cleanSpace()) }, Modifier.fillMaxWidth().testTag("cleanSpace"))
                }
                Button(w.close, close, Modifier.fillMaxWidth(), Look.Quiet)
            }

        ServerSheet.Zone -> ZoneSheet(general.value, close) { program(CareCommands.setTimeZone(it)) }
        ServerSheet.Diagnosis -> RepairSheet(activity, settings, close, ::look)
        ServerSheet.Rest -> RestSheet(activity, state, general, ::program, { opened = it }, close)
        ServerSheet.Alone -> AloneSheet(activity, general.value?.program, ::program, close)
        ServerSheet.Old ->
            Sheet(pages.settingsPage_groups["antigas"].orEmpty(), close) {
                LeavingCard(activity, titled = false)
                Button(w.close, close, Modifier.fillMaxWidth(), Look.Quiet)
            }

        ServerSheet.Happened -> HappenedSheet(activity, close)
        ServerSheet.Remove -> RemoveSheet(activity, state, settings, close)
        null -> {}
    }
}

/** Who manages and does not own the server has only its name, and the way to change it. */
@Composable
internal fun ServerName(
    activity: MainActivity,
    state: TeamState,
) {
    var renaming by rememberSaveable { mutableStateOf(false) }
    var failure by rememberSaveable { mutableStateOf("") }
    ServerHead(state, attention = false) { renaming = true }
    Failure(failure)
    if (renaming) {
        RenameSheet(state, { renaming = false }) {
            failure = ""
            activity.change(CareCommands.setServerName(it), { why -> failure = why })
        }
    }
}

/** The server by its name, how it is and, for who takes care of it, the way to name it anew. */
@Composable
private fun ServerHead(
    state: TeamState,
    attention: Boolean,
    rename: () -> Unit,
) {
    val pages = pageWords()
    val colors = LocalColors.current
    Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(12.dp), Alignment.CenterVertically) {
        Icon(Icons.server, colors.orange, size = 40.dp, lit = true)
        Column(Modifier.weight(1f)) {
            Title(state.workspace?.serverName ?: pages.preparing_server_unnamed, size = LetterSizes.s16)
            val standing = if (attention) pages.care_server_attention else pages.settingsPage_server_activeShort
            Say(standing, size = LetterSizes.s13, color = colors.muted)
        }
        if (state.manages) Button(pages.settingsPage_server_rename, rename, Modifier.testTag("renameServer"), height = BUTTON)
    }
}

@Composable
private fun ProgramCard(
    state: TeamState,
    general: General?,
    program: ServerProgram,
    ask: (Command) -> Unit,
) {
    val pages = pageWords()
    val colors = LocalColors.current
    var asking by rememberSaveable { mutableStateOf(false) }
    val newer = program.newer
    val problem = program.problem
    val said =
        when {
            problem != null -> pages.general_problems[problem].orEmpty()
            program.busy == "updating" -> pages.general_updating
            newer != null -> pages.general_current(program.version)
            program.lookedAt != null -> pages.general_upToDate
            else -> pages.general_neverLooked
        }
    val restarting = program.busy == "restarting"
    val atWork = general?.atWork.orEmpty()
    Card {
        Title(pages.settingsPage_groups["programa"].orEmpty(), size = LetterSizes.s16)
        // The image of a container, and a package of the system, are changed where they are installed.
        if (!program.contained && !program.packaged) {
            Switch(pages.general_selfUpdate, program.selfUpdate, pages.general_selfUpdateHelp) { ask(CareCommands.setSelfUpdate(it)) }
        }
        val title = newer?.let(pages::general_available) ?: pages.general_version(program.version)
        Entry(title, said, wrong = problem != null, end = {
            if (!program.contained) {
                val update = program.latest != null
                Button(
                    if (update) pages.general_update else pages.general_look,
                    { ask(if (update) CareCommands.updateProgram() else CareCommands.lookProgram()) },
                    Modifier.testTag("programUpdate"),
                    look = if (update) Look.Strong else Look.Outline,
                    height = BUTTON,
                    enabled = program.busy == null,
                )
            }
        })
        Entry(pages.general_restart, if (restarting) pages.general_restarting else pages.general_restartHelp, end = {
            val label = if (restarting) pages.general_now else pages.general_restart
            Button(label, {
                // With nobody at work there is nothing to wait for.
                when {
                    restarting -> ask(CareCommands.restart(true))
                    atWork.isEmpty() -> ask(CareCommands.restart(false))
                    else -> asking = true
                }
            }, Modifier.testTag("restart"), height = BUTTON)
        })
    }
    if (asking) {
        val close = { asking = false }
        Sheet(pages.general_restartAsk, close) {
            atWork.forEach { work ->
                Entry(pages.general_atWork(state.agent(work.agentId).name, work.title), pages.general_goesOn)
            }
            Say(pages.general_restartText, size = LetterSizes.s13, color = colors.muted)
            Submit(pages.general_wait, {
                ask(CareCommands.restart(false))
                close()
            })
            Button(pages.general_now, {
                ask(CareCommands.restart(true))
                close()
            }, Modifier.fillMaxWidth())
        }
    }
}

/** With nothing written the server goes back to the name of its computer. */
@Composable
private fun RenameSheet(
    state: TeamState,
    onClose: () -> Unit,
    save: (String) -> Unit,
) {
    val w = LocalWords.current
    val pages = pageWords()
    val kept =
        state.workspace
            ?.takeIf { it.serverNamed }
            ?.serverName
            .orEmpty()
    var typed by rememberSaveable { mutableStateOf(kept) }
    Sheet(pages.preparing_server_change, onClose) {
        Say(pages.preparing_server_name, weight = FontWeight.Medium)
        Field(
            typed,
            { typed = it.take(NAME_MOST) },
            state.workspace?.serverName ?: pages.preparing_server_unnamed,
            Modifier.testTag("serverName"),
            boxed = true,
            label = pages.preparing_server_name,
        )
        Say(pages.preparing_server_help, size = LetterSizes.s13, color = LocalColors.current.muted)
        Submit(w.form_save, {
            save(typed.trim())
            onClose()
        }, Modifier.testTag("saveServerName"))
        Button(w.cancel, onClose, Modifier.fillMaxWidth(), Look.Quiet)
    }
}

@Composable
private fun BackupRowSheet(
    activity: MainActivity,
    settings: ServerSettings,
    copied: String,
    onClose: () -> Unit,
) {
    val w = LocalWords.current
    val pages = pageWords()
    var failure by rememberSaveable { mutableStateOf("") }
    var restoring by rememberSaveable { mutableStateOf(false) }
    Sheet(pages.settingsPage_groups["backup"].orEmpty(), onClose) {
        Failure(failure)
        Say(copied, color = if (settings.backup?.failed == true) LocalColors.current.redInk else LocalColors.current.ink)
        Submit(pages.care_server_copyNow, {
            failure = ""
            activity.change(CareCommands.backUp(), { failure = it }) {
                activity.graph.tell { read(PageQuestions.settings) }
            }
        }, Modifier.testTag("backUpNow"))
        Button(pages.copies_door, { restoring = true }, Modifier.fillMaxWidth().testTag("restoreBackup"))
        Button(w.close, onClose, Modifier.fillMaxWidth(), Look.Quiet)
    }
    if (restoring) BackupSheet(activity, settings.backup?.copies.orEmpty()) { restoring = false }
}

@Composable
private fun ZoneSheet(
    general: General?,
    onClose: () -> Unit,
    choose: (String?) -> Unit,
) {
    val w = LocalWords.current
    val pages = pageWords()
    val fixed = general?.time?.fixed
    var typed by rememberSaveable { mutableStateOf("") }
    val all = remember { ZoneId.getAvailableZoneIds().sorted() }
    val found = remember(typed) { all.filter { it.replace('_', ' ').contains(typed.trim(), ignoreCase = true) } }

    fun pick(zone: String?) {
        choose(zone)
        onClose()
    }
    Sheet(pages.settingsPage_server_zone, onClose) {
        Field(typed, { typed = it }, pages.general_zone, Modifier.testTag("zoneSearch"), leading = Icons.search)
        Option(pages.general_zoneAuto(zoneSaid(general?.time?.zone, w.language)), fixed == null, { pick(null) })
        // Some hundreds: only what shows is made.
        LazyColumn(Modifier.fillMaxWidth().heightIn(max = 320.dp)) {
            items(found, key = { it }) { zone ->
                Option(zone.replace('_', ' '), zone == fixed, { pick(zone) }, Modifier.testTag("zone-$zone"))
            }
        }
        Button(w.close, onClose, Modifier.fillMaxWidth(), Look.Quiet)
    }
}

/** What is used seldom: the bots paused, what the server does alone, what happened and the removal. */
@Composable
private fun RestSheet(
    activity: MainActivity,
    state: TeamState,
    general: Answer<General>,
    program: (Command) -> Unit,
    open: (ServerSheet) -> Unit,
    onClose: () -> Unit,
) {
    val w = LocalWords.current
    val pages = pageWords()
    val leaving = told(activity, MineCommands.leaving(), "leaving", Leaving.serializer())
    val paused = state.workspace?.botsPaused == true
    Sheet(pages.settingsPage_server_rest, onClose) {
        Failure(general.failure)
        val help = if (paused) pages.care_server_pausedHelp else pages.care_server_pauseHelp
        Switch(pages.care_server_bots, !paused, help) { program(CareCommands.setBotsPaused(!it)) }
        LinkRow(pages.care_alone_title, pages.settingsPage_server_aloneNote, { open(ServerSheet.Alone) }, Modifier.testTag("careAlone"))
        val old =
            leaving.value?.let { told ->
                told.months?.let { "${pages.settingsPage_server_old}: ${pages.leaving_months[it.toString()].orEmpty()}" }
                    ?: pages.settingsPage_server_kept
            } ?: pages.settingsPage_loading
        LinkRow(pages.settingsPage_groups["antigas"].orEmpty(), old, { open(ServerSheet.Old) }, Modifier.testTag("oldChats"))
        LinkRow(pages.care_happened_title, pages.settingsPage_server_historyNote, { open(ServerSheet.Happened) })
        Button(
            pages.care_removing_open,
            { open(ServerSheet.Remove) },
            Modifier.fillMaxWidth().testTag("removeServer"),
            Look.Danger,
        )
        Button(w.close, onClose, Modifier.fillMaxWidth(), Look.Quiet)
    }
}

/** What the server resolves by itself in the calm hour, with no bot in it. */
@Composable
private fun AloneSheet(
    activity: MainActivity,
    program: ServerProgram?,
    ask: (Command) -> Unit,
    onClose: () -> Unit,
) {
    val w = LocalWords.current
    val pages = pageWords()
    val care = told(activity, CareCommands.careAlone(), "care", CareAlone.serializer())
    val tools = told(activity, CareCommands.toolsInDay(), "care", ToolsInDay.serializer())

    fun set(
        on: Boolean,
        space: Boolean,
    ) {
        care.answer.failure = ""
        care.answer.ask(activity, w, CareCommands.setCareAlone(on, space), "care", CareAlone.serializer()) {
            // Turned on whole, the program and the tools come on with it.
            tools.answer.ask(activity, w, CareCommands.toolsInDay(), "care", ToolsInDay.serializer())
            ask(CareCommands.general())
        }
    }
    Sheet(pages.care_alone_title, onClose) {
        Failure(care.answer.failure.ifEmpty { tools.answer.failure })
        val kept = care.value
        if (kept != null) {
            Switch(pages.care_alone_title, kept.on, pages.care_alone_note) { set(it, it) }
        }
        if (kept?.on == true) {
            // The image of a container is changed where it is run.
            if (program != null && !program.contained) {
                Switch(pages.care_alone_program, program.selfUpdate && program.atNight, pages.care_alone_programHelp) { on ->
                    ask(CareCommands.setSelfUpdate(on))
                    if (on && !program.atNight) ask(CareCommands.setUpdates(true, program.test))
                }
            }
            tools.value?.let { held ->
                Switch(pages.care_alone_tools, held.on, pages.care_alone_toolsHelp) {
                    tools.answer.ask(activity, w, CareCommands.setToolsInDay(it), "care", ToolsInDay.serializer())
                }
            }
            Switch(pages.care_alone_space, kept.space, pages.care_alone_spaceHelp) { set(true, it) }
        }
        Button(w.close, onClose, Modifier.fillMaxWidth(), Look.Quiet)
    }
}
