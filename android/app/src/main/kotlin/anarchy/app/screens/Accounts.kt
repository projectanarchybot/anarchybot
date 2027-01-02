// The accounts of Claude Code and Codex in the settings of the phone: signed in, changed and left, and their
// programs installed, updated and repaired (web/src/settings).
package anarchy.app.screens

import anarchy.app.MainActivity
import anarchy.app.graph
import anarchy.app.ui.Button
import anarchy.app.ui.Card
import anarchy.app.ui.Entry
import anarchy.app.ui.Field
import anarchy.app.ui.Look
import anarchy.app.ui.Meter
import anarchy.app.ui.Say
import anarchy.app.ui.Sheet
import anarchy.app.ui.Submit
import anarchy.app.ui.Tag
import anarchy.app.ui.Title
import anarchy.shared.contract.Account
import anarchy.shared.contract.AccountEntry
import anarchy.shared.contract.Command
import anarchy.shared.contract.Installation
import anarchy.shared.contract.ProgramNews
import anarchy.shared.contract.ServerSettings
import anarchy.shared.contract.SettingsCommands
import anarchy.shared.generated.Icons
import anarchy.shared.generated.LetterSizes
import anarchy.shared.generated.PageWords
import anarchy.shared.look.BrandMark
import anarchy.shared.look.Icon
import anarchy.shared.look.LocalColors
import anarchy.shared.look.LocalWords
import anarchy.shared.look.brandOf
import anarchy.shared.look.pageWords
import anarchy.shared.state.PageQuestions
import android.content.ClipData
import android.content.ClipboardManager
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.core.net.toUri
import kotlinx.coroutines.delay
import kotlinx.serialization.builtins.nullable

/** The names of the programs, as web/src/lib/texts.ts writes them. */
internal val TOOL_NAMES = mapOf("claude" to "Claude Code", "codex" to "Codex")

/** How often the server is asked how an installation goes, and how a sign-in goes. */
private const val INSTALL_EVERY_MS = 700L
private const val ENTRY_EVERY_MS = 1000L

private fun titleOf(
    pages: PageWords,
    account: Account,
): String {
    val engine = ENGINE_NAMES[account.engine] ?: account.engine
    return when {
        account.account == "included" -> "$engine, ${pages.accounts_included}"
        account.name.isEmpty() -> TOOL_NAMES[account.engine] ?: account.engine
        else -> "$engine, ${account.name}"
    }
}

/** How far an installation is, from 0 to 100. */
private fun percent(installing: Installation): Int {
    val total = installing.total?.takeIf { it > 0 } ?: return 0
    return (100 * installing.done / total).toInt()
}

private fun progress(
    pages: PageWords,
    installing: Installation,
): String {
    installing.failed?.let { return pages.otherTools_failed[it].orEmpty() }
    return when (installing.step) {
        "download" -> pages.accounts_downloading(percent(installing))
        "wait" -> pages.accounts_waitingBots
        else -> pages.accounts_checking
    }
}

@Composable
internal fun AccountsCard(
    activity: MainActivity,
    settings: ServerSettings,
) {
    val w = LocalWords.current
    val pages = pageWords()
    // Where only API keys are taken, nothing is signed in or installed from here.
    val signsIn = settings.accounts.any { it.command != null }
    val tools = remember { Answer<ProgramNews>() }
    var entering by rememberSaveable { mutableStateOf<String?>(null) }
    var opened by rememberSaveable { mutableStateOf<String?>(null) }

    fun refresh() = activity.graph.tell { read(PageQuestions.settings) }

    fun ask(command: Command) = tools.ask(activity, w, command, "tools", ProgramNews.serializer())
    LaunchedEffect(signsIn) { if (signsIn) ask(SettingsCommands.tools(look = true)) }

    val installing = tools.value?.installing?.takeIf { it.id in TOOL_NAMES }
    val running = installing != null && installing.failed == null
    var ran by rememberSaveable { mutableStateOf(false) }
    LaunchedEffect(running) {
        if (running) {
            ran = true
            while (true) {
                delay(INSTALL_EVERY_MS)
                ask(SettingsCommands.tools(look = false))
            }
        } else if (ran) {
            // What the installation changed is in the settings.
            ran = false
            refresh()
        }
    }

    Card {
        Title(pages.settingsPage_groups["modelos"].orEmpty(), size = LetterSizes.s16)
        Failure(tools.failure)
        settings.accounts.forEach { account ->
            val program = settings.engines.find { it.engine == account.engine }
            val own = installing?.takeIf { account.chosen && it.id == account.engine }
            val installed = program?.installed == true
            val broken = signsIn && account.chosen && program?.broken == true
            val title = titleOf(pages, account)
            val detail =
                when {
                    own != null -> progress(pages, own)
                    account.account == "included" -> pages.accounts_includedNote
                    account.account == "key" -> pages.services_keyEnding(account.keyEnd.orEmpty())
                    broken -> pages.accounts_broken
                    account.account == "login" -> pages.accounts_login
                    !signsIn -> pages.accounts_noKey
                    !installed -> pages.accounts_notInstalled
                    else -> pages.accounts_signedOut
                }
            val open = if (signsIn && account.account != "included") ({ opened = account.id }) else null
            AccountRow(brandOf(account.engine), title, detail, open) {
                when {
                    own?.failed != null ->
                        RowButton(pages.otherTools_retry, title) { ask(SettingsCommands.installTool(account.engine)) }

                    own != null ->
                        RowButton(pages.otherTools_stop, title, Look.Quiet) { ask(SettingsCommands.stopInstalling()) }

                    broken -> RowButton(pages.accounts_repair, title) { ask(SettingsCommands.installTool(account.engine)) }

                    signsIn && account.chosen && account.account == null && !installed ->
                        RowButton(pages.otherTools_install, title) { ask(SettingsCommands.installTool(account.engine)) }

                    account.account == null && account.command != null && installed ->
                        RowButton(pages.otherTools_enter, title) { entering = account.id }

                    account.account == null -> Tag(if (signsIn) pages.accounts_noLogin else pages.accounts_noKey)

                    account.chosen -> Tag(pages.accounts_inUse, "green")

                    else -> Tag(pages.accounts_ready)
                }
            }
            if (own != null && own.failed == null) {
                Meter(if (own.step == "download") percent(own) / 100f else 1f, bars = 30, height = 8.dp)
            }
        }
        if (signsIn) {
            tools.value?.programs.orEmpty().filter { it.engine != installing?.id }.forEach { one ->
                val name = TOOL_NAMES[one.engine] ?: one.engine
                val now =
                    settings.engines
                        .find { it.engine == one.engine }
                        ?.version
                        .orEmpty()
                AccountRow(brandOf(one.engine), name, pages.accounts_newer(now, one.newer), null) {
                    RowButton(pages.otherTools_update, name) { ask(SettingsCommands.updateTool(one.engine)) }
                }
            }
        }
    }

    settings.accounts.find { it.id == entering }?.let { account ->
        EnterSheet(activity, account) {
            entering = null
            refresh()
        }
    }
    settings.accounts.find { it.id == opened }?.let { account ->
        AccountSheet(activity, account, titleOf(pages, account), { opened = null }) {
            opened = null
            entering = account.id
        }
    }
}

@Composable
internal fun AccountRow(
    brand: String?,
    title: String,
    detail: String,
    open: (() -> Unit)?,
    end: @Composable () -> Unit,
) = Entry(title, detail, open, lead = { BrandMark(brand) }, end = end)

/** A button at the end of a row, which TalkBack reads with whose it is. */
@Composable
private fun RowButton(
    text: String,
    of: String,
    look: Look = Look.Outline,
    act: () -> Unit,
) = Button(text, act, Modifier.semantics { contentDescription = "$text: $of" }, look, 44.dp)

/** What is done with an account: another in its place, or out. */
@Composable
private fun AccountSheet(
    activity: MainActivity,
    account: Account,
    title: String,
    onClose: () -> Unit,
    enter: () -> Unit,
) {
    val pages = pageWords()
    var failure by rememberSaveable { mutableStateOf("") }

    fun done(command: Command) =
        activity.change(command, { failure = it }) {
            activity.graph.tell { read(PageQuestions.settings) }
            onClose()
        }
    Sheet(title, onClose) {
        Failure(failure)
        if (account.account == "login" && account.command != null) {
            Button(pages.accounts_switchAccount, enter, Modifier.fillMaxWidth())
            Button(pages.accounts_leave, { done(SettingsCommands.accountLeave(account.id)) }, Modifier.fillMaxWidth(), Look.Quiet)
            Say(pages.accounts_leaveNote, size = LetterSizes.s13, color = LocalColors.current.muted)
        } else if (account.account == null && account.command != null) {
            Button(pages.otherTools_enter, enter, Modifier.fillMaxWidth())
        }
        if (!account.chosen) {
            Button(pages.accounts_use, { done(SettingsCommands.useAccount(account.id)) }, Modifier.fillMaxWidth())
        }
    }
}

/** Signing one account in, on the page of its maker. */
@Composable
internal fun EnterSheet(
    activity: MainActivity,
    account: Account,
    onClose: () -> Unit,
) {
    val w = LocalWords.current
    val pages = pageWords()
    val colors = LocalColors.current
    val answer = remember { Answer<AccountEntry?>() }
    // The server keeps none any more, as after it started again.
    var gone by remember { mutableStateOf(false) }
    var code by remember { mutableStateOf("") }

    fun ask(command: Command) = answer.ask(activity, w, command, "entry", AccountEntry.serializer().nullable) { gone = it == null }

    fun enter() {
        code = ""
        answer.value = null
        ask(SettingsCommands.accountEnter(account.id))
    }

    fun close() {
        activity.graph.tell { askOnce(SettingsCommands.accountStop(account.id)) {} }
        onClose()
    }
    var begun by rememberSaveable { mutableStateOf(false) }
    LaunchedEffect(Unit) {
        if (begun) ask(SettingsCommands.accountEntry(account.id)) else enter()
        begun = true
    }

    val entry = answer.value
    val step = entry?.step
    val going = step == "waiting" || step == "checking"
    LaunchedEffect(going || step == "starting") {
        while (going || step == "starting") {
            delay(ENTRY_EVERY_MS)
            ask(SettingsCommands.accountEntry(account.id))
        }
    }
    LaunchedEffect(step) { if (step == "done") close() }

    val failure = if (gone) "other" else entry?.failure
    Sheet(pages.entry_title(ENGINE_NAMES[account.engine] ?: account.engine), ::close) {
        Failure(answer.failure)
        when {
            failure != null -> {
                val spent = failure == "code" || failure == "expired"
                Icon(Icons.triangleAlert, colors.orange, size = 32.dp)
                Say(if (spent) pages.entry_spent else pages.entry_failed, weight = FontWeight.SemiBold)
                val why =
                    when {
                        spent -> pages.entry_spentText
                        failure == "refused" -> pages.entry_refused(account.engine)
                        failure == "network" -> pages.entry_network
                        failure == "missing" -> pages.entry_missing
                        failure == "old" -> pages.entry_old
                        else -> pages.entry_other
                    }
                Say(why, size = LetterSizes.s13, color = colors.muted)
                entry?.setting?.let { at ->
                    Button(pages.entry_openSetting, { open(activity, at) }, Modifier.fillMaxWidth(), icon = Icons.arrowUpRight)
                }
                Button(pages.entry_again, ::enter, Modifier.fillMaxWidth())
            }

            going && account.engine == "claude" -> {
                Step(1, pages.entry_claudeFirst)
                val address = entry.address.orEmpty()
                PageButton(pages.entry_open(siteOf(address))) { open(activity, address) }
                Step(2, pages.entry_claudeSecond)

                fun send() {
                    if (code.isNotBlank()) ask(SettingsCommands.accountCode(account.id, code.trim()))
                }
                Field(
                    code,
                    { code = it },
                    pages.entry_code,
                    Modifier.testTag("accountCode"),
                    onDone = ::send,
                    boxed = true,
                    secret = true,
                )
                Submit(pages.entry_enter, ::send, enabled = code.isNotBlank() && step == "waiting")
            }

            going -> {
                CodeSteps(
                    entry,
                    copy = { theirs ->
                        val board = activity.getSystemService(ClipboardManager::class.java)
                        board.setPrimaryClip(ClipData.newPlainText(pages.entry_code, theirs))
                    },
                    open = { open(activity, entry.address.orEmpty()) },
                )
            }

            answer.failure.isEmpty() -> Say(pages.entry_starting, size = LetterSizes.s13, color = colors.muted)
        }
        Button(w.cancel, ::close, Modifier.fillMaxWidth(), Look.Quiet)
    }
}

/** The two parts of the name of a site, which the button says. */
private fun siteOf(address: String) =
    address
        .toUri()
        .host
        .orEmpty()
        .split('.')
        .takeLast(2)
        .joinToString(".")

@Composable
private fun PageButton(
    text: String,
    press: () -> Unit,
) = Button(text, press, height = 44.dp, icon = Icons.arrowUpRight)

/** The code the maker gives: carried to its page by the address, or copied by the button that opens it. */
@Composable
internal fun CodeSteps(
    entry: AccountEntry,
    copy: (String) -> Unit,
    open: () -> Unit,
) {
    val pages = pageWords()
    val colors = LocalColors.current
    val theirs = entry.code.orEmpty()
    val site = siteOf(entry.address.orEmpty())
    Step(1, if (entry.codeCarried) pages.entry_codeCarried else pages.entry_codePaste)
    Box(Modifier.fillMaxWidth().background(colors.field, RoundedCornerShape(14.dp)).padding(16.dp)) {
        Title(theirs, size = LetterSizes.s18)
    }
    if (entry.codeCarried) {
        PageButton(pages.entry_open(site), open)
    } else {
        PageButton(pages.entry_copyOpen(site)) {
            copy(theirs)
            open()
        }
    }
    Say(pages.entry_codexNote, size = LetterSizes.s13, color = colors.muted)
}

@Composable
private fun Step(
    number: Int,
    text: String,
) {
    Row(horizontalArrangement = Arrangement.spacedBy(12.dp), verticalAlignment = Alignment.CenterVertically) {
        Box(Modifier.size(24.dp).clip(CircleShape).background(LocalColors.current.field), Alignment.Center) {
            Say(number.toString(), size = LetterSizes.s13, weight = FontWeight.SemiBold)
        }
        Say(text, Modifier.weight(1f))
    }
}
