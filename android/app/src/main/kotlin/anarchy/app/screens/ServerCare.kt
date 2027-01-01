// Everything of the server in one place, each thing with the button that solves it (web/src/care):
// the card, what putting it right found, the backups to go back to, what happened and the removal.
package anarchy.app.screens

import anarchy.app.MainActivity
import anarchy.app.graph
import anarchy.app.ui.Button
import anarchy.app.ui.Card
import anarchy.app.ui.Divider
import anarchy.app.ui.Entry
import anarchy.app.ui.Field
import anarchy.app.ui.Look
import anarchy.app.ui.Say
import anarchy.app.ui.Sheet
import anarchy.app.ui.Switch
import anarchy.app.ui.Tag
import anarchy.app.ui.Title
import anarchy.app.ui.pastDay
import anarchy.app.ui.timeOf
import anarchy.app.ui.workTime
import anarchy.app.ui.writtenAt
import anarchy.shared.contract.Account
import anarchy.shared.contract.Ahead
import anarchy.shared.contract.CareCommands
import anarchy.shared.contract.Checkup
import anarchy.shared.contract.Command
import anarchy.shared.contract.Commands
import anarchy.shared.contract.CopiesSent
import anarchy.shared.contract.FixFound
import anarchy.shared.contract.Fixing
import anarchy.shared.contract.General
import anarchy.shared.contract.Happened
import anarchy.shared.contract.KeptBackup
import anarchy.shared.contract.Moments
import anarchy.shared.contract.ServerMark
import anarchy.shared.contract.ServerProgram
import anarchy.shared.contract.ServerSettings
import anarchy.shared.contract.Space
import anarchy.shared.generated.Art
import anarchy.shared.generated.Icons
import anarchy.shared.generated.LetterSizes
import anarchy.shared.link.Said
import anarchy.shared.link.Why
import anarchy.shared.look.Icon
import anarchy.shared.look.LocalColors
import anarchy.shared.look.LocalWords
import anarchy.shared.look.pageWords
import anarchy.shared.state.PageQuestions
import anarchy.shared.state.TeamState
import anarchy.shared.things.fileSize
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.ExperimentalComposeUiApi
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.testTagsAsResourceId
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.withContext
import java.time.LocalDate

/** How often it is asked how far the looking goes. */
private const val FIXING_MS = 700L

/** And how the program fares, only while it is busy with itself. */
private const val BUSY_MS = 1_000L

private enum class CareSheet { Repair, Happened, Remove }

@Composable
internal fun ServerCareCard(
    activity: MainActivity,
    state: TeamState,
    settings: ServerSettings,
) {
    val w = LocalWords.current
    val pages = pageWords()
    val colors = LocalColors.current
    val checkup = remember { Answer<Checkup>() }
    val space = remember { Answer<Space>() }
    val general = remember { Answer<General>() }
    var opened by rememberSaveable { mutableStateOf<CareSheet?>(null) }
    var failure by rememberSaveable { mutableStateOf("") }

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

    val paused = state.workspace?.botsPaused == true
    Card {
        Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(12.dp), Alignment.CenterVertically) {
            Icon(Icons.server, colors.green, size = 24.dp)
            val name = state.workspace?.serverName ?: pages.settingsPage_groups["tudo"].orEmpty()
            Title(name, Modifier.weight(1f), LetterSizes.s16)
            checkup.value?.let {
                if (it.problems.isEmpty()) {
                    Tag(pages.care_server_fine, "green", dot = true)
                } else {
                    Tag(pages.care_server_attention, "orange")
                }
            }
        }
        Failure(failure.ifEmpty { general.failure.ifEmpty { space.failure } })
        ProgramEntry(now, ::program)
        val backup = settings.backup
        val copied =
            when {
                backup == null -> pages.settingsPage_loading
                backup.failed -> pages.backup_failed
                else -> backup.at?.let { writtenAt(it) } ?: pages.backup_none
            }
        Entry(pages.care_server_copy, copied, wrong = backup?.failed == true, weight = FontWeight.SemiBold) {
            Button(pages.care_server_copyNow, {
                failure = ""
                activity.change(CareCommands.backUp(), { failure = it }) {
                    activity.graph.tell { read(PageQuestions.settings) }
                }
            }, height = 44.dp)
        }
        val room = space.value
        val free =
            room?.let {
                val left = w.fileSize((it.total - it.used).coerceAtLeast(0))
                if (it.cleanable > 0) {
                    pages.care_server_freeAndCleanable(left, w.fileSize(it.cleanable))
                } else {
                    pages.care_server_free(left)
                }
            } ?: pages.settingsPage_loading
        Entry(pages.care_server_space, free, weight = FontWeight.SemiBold) {
            if (room != null && room.cleanable > 0) {
                Button(pages.care_server_clean, { measure(CareCommands.cleanSpace()) }, height = 44.dp)
            }
        }
        val help = if (paused) pages.care_server_pausedHelp else pages.care_server_pauseHelp
        Switch(pages.care_server_bots, !paused, help) { on -> program(CareCommands.setBotsPaused(!on)) }
        Divider()
        Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(8.dp)) {
            Button(pages.care_fixing_title, { opened = CareSheet.Repair }, Modifier.weight(1f).testTag("repair"))
            Button(pages.care_happened_title, { opened = CareSheet.Happened }, Modifier.weight(1f), Look.Quiet)
        }
        Button(pages.care_removing_open, { opened = CareSheet.Remove }, Modifier.fillMaxWidth(), Look.Quiet)
    }

    when (opened) {
        CareSheet.Repair -> RepairSheet(activity, settings, { opened = null }, ::look)
        CareSheet.Happened -> HappenedSheet(activity) { opened = null }
        CareSheet.Remove -> RemoveSheet(activity, state, settings) { opened = null }
        null -> {}
    }
}

@Composable
private fun ProgramEntry(
    program: ServerProgram?,
    ask: (Command) -> Unit,
) {
    val pages = pageWords()
    val newer = program?.newer
    val problem = program?.problem
    val said =
        when {
            program == null -> pages.settingsPage_loading
            problem != null -> pages.general_problems[problem].orEmpty()
            program.busy == "updating" -> pages.general_updating
            newer != null -> pages.general_ready(newer)
            program.lookedAt != null && program.wentBack == null -> pages.care_server_upToDate(program.version)
            else -> pages.general_version(program.version)
        }
    Entry(pages.care_server_program, said, wrong = problem != null, weight = FontWeight.SemiBold) {
        // The image of a container is changed where it is run.
        if (program != null && !program.contained) {
            val update = program.latest != null
            val label = if (update) pages.general_update else pages.general_look
            Button(label, {
                ask(if (update) CareCommands.updateProgram() else CareCommands.lookProgram())
            }, height = 44.dp, enabled = program.busy == null)
        }
    }
}

@Composable
private fun RepairSheet(
    activity: MainActivity,
    settings: ServerSettings,
    onClose: () -> Unit,
    changed: () -> Unit,
) {
    val w = LocalWords.current
    val pages = pageWords()
    val fixing = remember { Answer<Fixing>() }
    var failure by rememberSaveable { mutableStateOf("") }
    var entering by rememberSaveable(stateSaver = wired(Account.serializer())) { mutableStateOf<Account?>(null) }
    var restoring by rememberSaveable { mutableStateOf(false) }

    fun ask(command: Command) = fixing.ask(activity, w, command, "care", Fixing.serializer())

    fun start() {
        failure = ""
        fixing.failure = ""
        ask(CareCommands.fix())
    }

    /** Does something that may put it right, and looks again. */
    fun solve(command: Command) = activity.change(command, { failure = it }) { start() }

    LaunchedEffect(Unit) { start() }
    val running = fixing.value?.running
    LaunchedEffect(running) {
        while (running == true) {
            delay(FIXING_MS)
            ask(CareCommands.fixing())
        }
        // The card says how the server is after it.
        if (running == false) changed()
    }

    Sheet(pages.care_fixing_title, onClose) {
        Failure(failure.ifEmpty { fixing.failure })
        fixing.value?.found.orEmpty().forEach { found ->
            val account = settings.accounts.find { it.engine == found.part && it.command != null }
            val tool = found.part == "claude" || found.part == "codex"
            FoundEntry(found) {
                when {
                    found.state != "needs" -> {}
                    found.why == "signedOut" && account != null ->
                        Button(pages.care_fixing_enter, { entering = account }, height = 44.dp)

                    // Without a way to sign it in here, the card of the accounts under this sheet installs it.
                    found.why == "notThere" && tool ->
                        Button(pages.care_fixing_enter, { account?.let { entering = it } ?: onClose() }, height = 44.dp)

                    found.why == "damaged" -> Button(pages.copies_door, { restoring = true }, height = 44.dp)

                    found.why == "full" ->
                        Button(pages.care_server_clean, { solve(CareCommands.cleanSpace()) }, height = 44.dp)

                    found.why == "notCopied" ->
                        Button(pages.care_server_copyNow, { solve(CareCommands.backUp()) }, height = 44.dp)
                }
            }
        }
        val at = fixing.value?.now
        if (running == true && at != null) {
            Say(pages.care_fixing_looking(pages.care_fixing_parts[at].orEmpty()), color = LocalColors.current.muted)
        }
        if (fixing.value == null && fixing.failure.isEmpty()) {
            Say(pages.settingsPage_loading, color = LocalColors.current.muted)
        }
        if (running != true) Button(pages.care_fixing_again, ::start, Modifier.fillMaxWidth())
        Button(w.close, onClose, Modifier.fillMaxWidth(), Look.Quiet)
    }

    entering?.let { account ->
        EnterSheet(activity, account) {
            entering = null
            start()
        }
    }
    if (restoring) BackupSheet(activity, settings.backup?.copies.orEmpty()) { restoring = false }
}

/** The backups to go back to: one is chosen, what leaves with it is read, and only then it is done. */
@Composable
private fun BackupSheet(
    activity: MainActivity,
    copies: List<KeptBackup>,
    onClose: () -> Unit,
) {
    val w = LocalWords.current
    val pages = pageWords()
    val colors = LocalColors.current
    val moments = remember { Answer<Moments>() }
    val ahead = remember { Answer<Ahead>() }
    var failure by rememberSaveable { mutableStateOf("") }
    var sent by remember { mutableStateOf(false) }
    var going by remember { mutableStateOf(false) }
    LaunchedEffect(Unit) { moments.ask(activity, w, CareCommands.moments(), "care", Moments.serializer()) }

    fun look(at: Long) {
        ahead.failure = ""
        ahead.ask(activity, w, CareCommands.ahead(at), "care", Ahead.serializer())
    }

    fun back(at: Long) {
        sent = true
        failure = ""
        activity.change(CareCommands.goBack(at), {
            sent = false
            failure = it
        }) { going = true }
    }

    val asked = ahead.value
    val title = asked?.let { pages.copies_sure(writtenAt(it.at)) } ?: pages.copies_door
    Sheet(title, onClose) {
        Failure(failure.ifEmpty { ahead.failure.ifEmpty { moments.failure } })
        if (going) {
            Say(pages.care_moments_going)
        } else if (asked != null) {
            val first = asked.first
            Say(
                if (first == null) {
                    pages.copies_nothing
                } else {
                    pages.copies_leaves(asked.messages, asked.files, dayOf(first) == LocalDate.now())
                },
            )
            Entry(
                pages.copies_stops,
                pages.copies_using(asked.people),
                weight = FontWeight.SemiBold,
                lead = { Icon(Icons.triangleAlert, colors.orange, size = 24.dp) },
            )
            Button(pages.care_moments_go, { back(asked.at) }, Modifier.fillMaxWidth(), Look.Strong, enabled = !sent)
        } else {
            val read = moments.value
            if (read == null && moments.failure.isEmpty()) {
                Say(pages.settingsPage_loading, color = colors.muted)
            }
            if (read?.went?.failed == true) Failure(pages.care_moments_failed)
            val point = read?.points?.firstOrNull()
            point?.let {
                Entry(writtenAt(it.at), pages.care_moments_before(it.name), weight = FontWeight.SemiBold) {
                    Button(pages.care_moments_go, { look(it.at) }, height = 44.dp)
                }
            }
            copies.forEach { copy ->
                val name = if (copy.before) pages.copies_before else pages.copies_copy(writtenAt(copy.at))
                Entry(name, pages.copies_checked(w.fileSize(copy.bytes)), weight = FontWeight.SemiBold) {
                    Button(pages.care_moments_go, { look(copy.at) }, height = 44.dp)
                }
            }
            if (read != null && point == null && copies.isEmpty()) {
                Say(pages.care_moments_none, color = colors.muted)
            }
        }
        Button(w.close, onClose, Modifier.fillMaxWidth(), Look.Quiet)
    }
}

@Composable
private fun FoundEntry(
    found: FixFound,
    end: @Composable () -> Unit,
) {
    val pages = pageWords()
    val colors = LocalColors.current
    val needs = found.state == "needs"
    val tool = found.part == "claude" || found.part == "codex"
    val account = pages.care_fixing_account[found.part].takeIf { needs && found.why == "signedOut" }
    val detail =
        when {
            needs -> pages.care_fixing_why[found.why].orEmpty()
            found.state == "fine" -> pages.care_fixing_fine
            tool -> pages.care_fixing_installedAgain
            else -> pages.care_fixing_fixed
        }
    Entry(
        account ?: pages.care_fixing_parts[found.part].orEmpty(),
        detail,
        weight = FontWeight.SemiBold,
        lead = {
            if (needs) {
                Icon(Icons.triangleAlert, colors.orange, size = 24.dp)
            } else {
                Box(Modifier.size(24.dp).background(colors.green, CircleShape), Alignment.Center) {
                    Icon(Icons.check, Color.White, size = 14.dp)
                }
            }
        },
        end = end,
    )
}

/** One thing that happened, in plain words. */
private class Happening(
    val art: Art,
    val color: Color,
    val title: String,
    val detail: String,
)

@Composable
private fun told(mark: ServerMark): Happening? {
    val w = LocalWords.current
    val pages = pageWords()
    val colors = LocalColors.current
    val moment = writtenAt(mark.at)
    return when (mark.what) {
        "out" -> {
            val day = dayOf(mark.from)
            val between =
                if (day == dayOf(mark.at)) {
                    pages.care_happened_sameDay(w.pastDay(day), timeOf(mark.from), timeOf(mark.at))
                } else {
                    pages.care_checkup_server_fromTo(writtenAt(mark.from), moment)
                }
            val art = if (mark.why == "power") Icons.plug else Icons.server
            Happening(art, colors.orange, pages.care_happened_out[mark.why].orEmpty(), between)
        }

        "version" -> {
            val title =
                if (mark.newer) {
                    pages.care_happened_updated(mark.version)
                } else {
                    pages.care_happened_downgraded(mark.version)
                }
            val detail = pages.care_happened_outFor(moment, workTime(mark.at - mark.from))
            Happening(Icons.refresh, colors.blue, title, detail)
        }

        "wentBack" -> {
            val detail = pages.care_happened_wentBackTo(moment, writtenAt(mark.to))
            Happening(Icons.refresh, colors.blue, pages.care_happened_wentBack, detail)
        }

        "notWentBack" -> Happening(Icons.refresh, colors.orange, pages.care_happened_notWentBack, moment)

        "copied" -> {
            val detail = pages.care_happened_sized(moment, w.fileSize(mark.bytes))
            Happening(Icons.archive, colors.green, pages.care_happened_copied, detail)
        }

        "notCopied" -> Happening(Icons.archive, colors.orange, pages.care_happened_notCopied, moment)

        "repaired" -> {
            val title = pages.care_happened_repaired(pages.care_fixing_parts[mark.part].orEmpty())
            Happening(Icons.wrench, colors.violet, title, moment)
        }

        "diskShort" -> Happening(Icons.triangleAlert, colors.orange, pages.care_happened_diskShort, moment)

        "serverConfirmed" -> {
            val title = pages.care_happened_serverConfirmed(mark.server)
            Happening(Icons.shield, colors.blue, title, moment)
        }

        "copyHandedOver" -> {
            val title = pages.care_happened_copyHandedOver(mark.server)
            Happening(Icons.shield, colors.blue, title, moment)
        }

        // One from a newer server, which this app has no words for.
        else -> null
    }
}

@Composable
private fun HappenedSheet(
    activity: MainActivity,
    onClose: () -> Unit,
) {
    val w = LocalWords.current
    val pages = pageWords()
    val happened = remember { Answer<Happened>() }

    fun read() {
        happened.failure = ""
        happened.ask(activity, w, CareCommands.happened(), "care", Happened.serializer())
    }
    LaunchedEffect(Unit) { read() }

    Sheet(pages.care_happened_title, onClose) {
        Failure(happened.failure)
        val marks = happened.value?.marks
        when {
            marks == null -> {
                if (happened.failure.isEmpty()) Say(pages.settingsPage_loading, color = LocalColors.current.muted)
            }

            marks.isEmpty() -> Say(pages.care_happened_none, color = LocalColors.current.muted)

            else ->
                marks.forEach { mark ->
                    told(mark)?.let { one ->
                        Entry(
                            one.title,
                            one.detail,
                            weight = FontWeight.SemiBold,
                            lead = { Icon(one.art, one.color, size = 36.dp) },
                        )
                    }
                }
        }
        if (happened.failure.isNotEmpty()) Button(pages.care_fixing_again, ::read, Modifier.fillMaxWidth())
        Button(w.close, onClose, Modifier.fillMaxWidth(), Look.Quiet)
    }
}

@OptIn(ExperimentalComposeUiApi::class)
@Composable
private fun RemoveSheet(
    activity: MainActivity,
    state: TeamState,
    settings: ServerSettings,
    onClose: () -> Unit,
) {
    val w = LocalWords.current
    val pages = pageWords()
    val colors = LocalColors.current
    val name = state.workspace?.serverName ?: "anarchy"
    val needsCode = settings.terminal?.needsCode == true
    val copies = remember { Answer<CopiesSent>() }
    var copy by rememberSaveable { mutableStateOf(true) }
    var typed by rememberSaveable { mutableStateOf("") }
    // Never saved with the screen.
    var password by remember { mutableStateOf("") }
    var failure by rememberSaveable { mutableStateOf("") }
    var sent by remember { mutableStateOf(false) }
    var entering by rememberSaveable { mutableStateOf(false) }
    val byAccount = activity.graph.byAccount
    // Once in, the way in closes by itself, and the sheet is there as it was left.
    val signing = entering && !byAccount
    if (needsCode) {
        // The way in lets go of the screen as it closes, so the sheet takes hold of it again.
        DisposableEffect(signing) {
            activity.secret(true)
            onDispose { activity.secret(false) }
        }
    }
    // Without an answer, the copy is offered as a download.
    LaunchedEffect(Unit) { copies.ask(activity, w, CareCommands.copies(), "care", CopiesSent.serializer()) }

    fun refused(why: String) {
        sent = false
        failure = why
    }

    /** Answered once the backup is out, over which the sheet of the removal shows meanwhile. */
    fun send(confirmation: String?) =
        activity.change(CareCommands.removeServer(typed.trim(), copy, confirmation), ::refused) { onClose() }

    fun remove() {
        if (!typed.trim().equals(name, ignoreCase = true)) {
            failure = pages.care_removing_wrongName
            return
        }
        failure = ""
        sent = true
        if (!needsCode) {
            send(null)
            return
        }
        // The server says where it is to be confirmed, and the password confirms it there.
        activity.change(Commands.confirmPerson("removeServer"), ::refused) { page ->
            activity.graph.tell {
                when (val said = withContext(Dispatchers.IO) { activity.graph.confirm(page, password) }) {
                    is Said.Got -> send(said.value)
                    // An account that is over is let go of, so that the sheet offers the way back in.
                    is Said.Failed -> {
                        if (said.why == Why.SignedOut) {
                            activity.graph.signingIn?.expired()
                            refused("")
                        } else {
                            refused(w.accountSaid(said))
                        }
                    }
                }
            }
        }
    }

    Sheet(pages.care_removing_title(name), onClose) {
        Failure(failure)
        Say(pages.care_removing_text)
        val where = if (copies.value?.sends == true) pages.care_removing_send else pages.care_removing_download
        Switch(pages.care_removing_copy, copy, where) { copy = it }
        Say(pages.care_removing_type(name), weight = FontWeight.Medium)
        Field(typed, { typed = it }, pages.care_removing_type(name), Modifier.testTag("removeName"), boxed = true)
        if (needsCode && byAccount) {
            Say(pages.places_proveText, color = colors.muted)
            Say(w.app_account_password, weight = FontWeight.Medium)
            Field(
                password,
                { password = it },
                "",
                Modifier.testTag("removePassword"),
                keyboard = KeyboardType.Password,
                hidden = true,
                boxed = true,
                label = w.app_account_password,
            )
        } else if (needsCode) {
            EnterAgain { entering = true }
        }
        val ready = !sent && typed.isNotBlank() && (!needsCode || byAccount && password.isNotEmpty())
        Button(pages.care_removing_go, ::remove, Modifier.fillMaxWidth(), Look.Danger, enabled = ready)
        Button(w.cancel, onClose, Modifier.fillMaxWidth(), Look.Quiet)
    }
    // Over the sheet, which keeps what was filled in.
    if (signing) {
        Dialog({ entering = false }, DialogProperties(usePlatformDefaultWidth = false, decorFitsSystemWindows = false)) {
            val over = Modifier.fillMaxSize().semantics { testTagsAsResourceId = true }.background(colors.window)
            Box(over.safeDrawingPadding().imePadding()) { Entrance(activity, expired = false) }
        }
    }
}

/** What only the account answers, once it is over: said, with the way back in. */
@Composable
internal fun EnterAgain(onEnter: () -> Unit) {
    val w = LocalWords.current
    Say(w.app_account_again, color = LocalColors.current.muted)
    Button(w.app_account_signIn, onEnter, Modifier.fillMaxWidth().testTag("removeSignIn"), Look.Strong)
}
