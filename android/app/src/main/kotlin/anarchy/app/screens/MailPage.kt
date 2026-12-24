// E-mail on a phone (web/src/mail/MailPage.svelte): the way to link an account, then the replies to
// approve, what was not answered and what arrived. Only the words of a message are shown, and nothing
// it links to is fetched.
package anarchy.app.screens

import anarchy.app.MainActivity
import anarchy.app.graph
import anarchy.app.ui.Button
import anarchy.app.ui.Card
import anarchy.app.ui.Confirm
import anarchy.app.ui.Field
import anarchy.app.ui.Header
import anarchy.app.ui.IconButton
import anarchy.app.ui.Look
import anarchy.app.ui.Say
import anarchy.app.ui.Segmented
import anarchy.app.ui.Submit
import anarchy.app.ui.whenOf
import anarchy.shared.contract.Command
import anarchy.shared.contract.MailAccount
import anarchy.shared.contract.MailAwaited
import anarchy.shared.contract.MailDraft
import anarchy.shared.contract.MailHead
import anarchy.shared.contract.MailList
import anarchy.shared.contract.PageCommands
import anarchy.shared.generated.Icons
import anarchy.shared.generated.LetterSizes
import anarchy.shared.look.BotFace
import anarchy.shared.look.LocalColors
import anarchy.shared.look.LocalWords
import anarchy.shared.look.named
import anarchy.shared.look.pageWords
import anarchy.shared.state.PageQuestions
import anarchy.shared.state.TeamState
import anarchy.shared.things.Ready
import anarchy.shared.things.daysUntil
import anarchy.shared.things.groupMail
import anarchy.shared.things.nameOf
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.CircleShape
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
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import kotlinx.serialization.builtins.ListSerializer
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import java.time.Instant
import java.time.LocalDate
import java.time.ZoneId

private const val IMAP_PORT = "993"
private const val SMTP_PORT = "465"

private fun dayAt(at: Long): LocalDate = Instant.ofEpochMilli(at).atZone(ZoneId.systemDefault()).toLocalDate()

/** What the pages of e-mail read, asked again when the server says it changed. */
@Composable
fun mailOf(
    activity: MainActivity,
    state: TeamState,
): Mail {
    val linked = state.workspace?.mailOf?.contains(state.me) == true
    LaunchedEffect(linked, state.workspace?.mailRev) {
        if (!linked) return@LaunchedEffect
        activity.graph.tell {
            read(PageQuestions.mailAccounts)
            read(PageQuestions.inbox)
            read(PageQuestions.mailDrafts)
            read(PageQuestions.mailAwaited)
        }
    }
    return Mail(
        linked,
        remember(state.read["mailAccounts"]) {
            state.readAs("mailAccounts", ListSerializer(MailAccount.serializer())).orEmpty()
        },
        remember(state.read["mail"]) { state.readAs("mail", MailList.serializer()) },
        remember(state.read["mailDrafts"]) { state.readAs("mailDrafts", ListSerializer(MailDraft.serializer())).orEmpty() },
        remember(state.read["mailAwaited"]) { state.readAs("mailAwaited", ListSerializer(MailAwaited.serializer())).orEmpty() },
    )
}

class Mail(
    val linked: Boolean,
    val accounts: List<MailAccount>,
    val inbox: MailList?,
    val drafts: List<MailDraft>,
    val awaited: List<MailAwaited>,
)

@Composable
fun MailScreen(
    activity: MainActivity,
    state: TeamState,
    way: Way,
) {
    val w = LocalWords.current
    val pages = pageWords()
    val colors = LocalColors.current
    val mail = mailOf(activity, state)
    var account by rememberSaveable { mutableStateOf("") }
    var search by rememberSaveable { mutableStateOf<String?>(null) }
    var newsletters by rememberSaveable { mutableStateOf(false) }
    var composing by rememberSaveable { mutableStateOf(false) }
    var linking by rememberSaveable { mutableStateOf(false) }
    var leaving by remember { mutableStateOf<List<MailHead>?>(null) }
    var sorted by rememberSaveable { mutableStateOf(false) }
    var offering by rememberSaveable { mutableStateOf(false) }
    if (offering) {
        LinkedOffers(activity, state, mail = true) { offering = false }
        return
    }
    if (!mail.linked || linking) {
        MailLink(activity, state, mail.accounts, { if (linking) linking = false else way.back() }) {
            linking = false
            offering = state.participates && state.bots.isNotEmpty()
        }
        return
    }
    val messages = mail.inbox?.messages.orEmpty()
    val groups =
        groupMail(messages, mail.drafts, mail.awaited, account.ifEmpty { null }, search.orEmpty())
    val today = LocalDate.now()

    // Makes a draft and opens it.
    fun write(
        name: String,
        value: String,
        text: String? = null,
    ) {
        val draft =
            buildJsonObject {
                put(name, value)
                text?.let { put("text", it) }
            }
        activity.graph.tell {
            ask(PageCommands.putMailDraft(draft)) { reply ->
                val made = reply.body["mailDraft"]?.let { read -> draftId(read) }
                if (made != null) way.go(Place.Page("email", made))
            }
        }
    }

    val actions =
        @Composable {
            IconButton(Icons.search, pages.mailPage_search, { search = if (search == null) "" else null }, size = 44.dp)
            if (state.participates && mail.accounts.isNotEmpty()) AddButton(pages.mailPage_write, "writeMail") { composing = true }
        }
    PageList(activity, state, way, "email", "mail", actions, 2) {
        if (mail.accounts.size > 1) {
            item {
                val options = listOf("" to pages.mailPage_all) + mail.accounts.map { it.id to it.name }
                Segmented(pages.mailPage_accounts, options, account, { account = it })
            }
        }
        search?.let { typed -> item { Field(typed, { search = it }, pages.mailPage_searchLabel, leading = Icons.search) } }
        mail.inbox
            ?.failed
            ?.takeIf { it.isNotEmpty() }
            ?.let { failed -> item { Failure(pages.mailPage_failed(failed.joinToString(", "))) } }
        if (sorted) {
            item {
                Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(12.dp), Alignment.CenterVertically) {
                    Say(pages.mailPage_archived, Modifier.weight(1f))
                    Button(pages.mailPage_undo, {
                        activity.graph.tell { write(PageCommands.undoMailSort()) }
                        sorted = false
                    }, look = Look.Quiet, height = 44.dp)
                }
            }
        }
        val nothing = groups.ready.isEmpty() && groups.waiting.isEmpty() && groups.arrived.isEmpty() && groups.newsletters.isEmpty()
        if (mail.inbox != null && nothing) {
            item { Say(if (search.isNullOrEmpty()) pages.mailPage_nothing else pages.mailPage_nothingFound, color = colors.muted) }
        }
        title(pages.mailPage_groups_ready, groups.ready)
        items(groups.ready, key = { "draft-${it.draft.id}" }) { ready ->
            ReadyRow(state, ready) { way.go(Place.Page("email", ready.draft.id)) }
        }
        title(pages.mailPage_groups_waiting, groups.waiting)
        items(groups.waiting, key = { "waiting-${it.accountId}-${it.messageId}" }) { sent ->
            MailRow(
                sent.name ?: sent.recipient,
                pages.mailPage_since(sent.subject, -daysUntil(dayAt(sent.sentAt), today).toInt()),
                whenOf(sent.sentAt),
            ) {
                if (state.participates) {
                    Button(pages.mailPage_chase, { write("follows", sent.messageId, pages.mailPage_chaseText) }, height = 40.dp)
                }
            }
        }
        val shown = if (newsletters) groups.arrived + groups.newsletters else groups.arrived
        title(pages.mailPage_groups_arrived, shown)
        items(shown, key = { "mail-${it.id}" }) { head ->
            MailRow(head.from.name.ifEmpty { head.from.address }, head.subject, whenOf(head.at), {
                way.go(Place.Page("email", head.id))
            })
        }
        if (groups.newsletters.isNotEmpty() && !newsletters) {
            item {
                Card {
                    Say(
                        pages.mailPage_newsletters(groups.newsletters.size),
                        Modifier.fillMaxWidth().heightIn(min = 44.dp).clickable(role = Role.Button) { newsletters = true },
                    )
                    if (state.participates) Button(pages.mailPage_leaveThem, { leaving = groups.newsletters }, height = 44.dp)
                }
            }
        }
        item { Button(pages.mailPage_linkAnother, { linking = true }, look = Look.Quiet, height = 44.dp) }
    }
    if (composing) Compose(activity, mail.accounts, account.ifEmpty { null }) { composing = false }
    leaving?.let { heads ->
        val one = heads.singleOrNull()?.takeIf { !it.newsletter }
        Confirm(
            Icons.mail,
            if (one != null) pages.mailPage_leaveOneTitle(one.from.name) else pages.mailPage_leaveTitle(heads.size),
            pages.mailPage_leaveText,
            pages.mailPage_leaveConfirm,
            { activity.graph.tell { heads.forEach { write(PageCommands.unsubscribeMail(it.id)) } } },
            { leaving = null },
        )
    }
}

private fun LazyListScope.title(
    text: String,
    of: List<Any>,
) {
    if (of.isNotEmpty()) item { Heading(text) }
}

@Composable
private fun ReadyRow(
    state: TeamState,
    ready: Ready,
    open: () -> Unit,
) {
    val colors = LocalColors.current
    val head = ready.answered
    val name =
        head?.from?.let { it.name.ifEmpty { it.address } } ?: nameOf(
            ready.draft.to
                .firstOrNull()
                .orEmpty(),
        )
    MailRow(name, head?.subject ?: ready.draft.subject, whenOf(head?.at ?: ready.draft.changedAt), open) {
        ready.draft.agentId?.let { id ->
            val bot = state.agent(id)
            BotFace(bot.shape, colors.named(bot.color), size = 32.dp)
        }
    }
}

@Composable
private fun MailRow(
    name: String,
    subject: String,
    time: String,
    open: (() -> Unit)? = null,
    end: @Composable () -> Unit = {},
) {
    val colors = LocalColors.current
    Row(
        Modifier
            .fillMaxWidth()
            .heightIn(min = 68.dp)
            .then(if (open == null) Modifier else Modifier.clickable(role = Role.Button, onClick = open)),
        Arrangement.spacedBy(14.dp),
        Alignment.CenterVertically,
    ) {
        Box(Modifier.size(44.dp).background(colors.field, CircleShape), Alignment.Center) {
            Say(name.take(1).uppercase(), weight = FontWeight.SemiBold)
        }
        Column(Modifier.weight(1f)) {
            Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(8.dp)) {
                Say(name, Modifier.weight(1f), weight = FontWeight.SemiBold, lines = 1)
                Say(time, size = LetterSizes.s13, color = colors.muted)
            }
            Say(subject, color = colors.muted, lines = 1)
        }
        end()
    }
}

/** The way to link an account, and those linked, as web/src/linking/LinkMail.svelte. */
@Composable
private fun MailLink(
    activity: MainActivity,
    state: TeamState,
    accounts: List<MailAccount>,
    back: () -> Unit,
    done: () -> Unit,
) {
    Secret(activity)
    val w = LocalWords.current
    val pages = pageWords()
    val colors = LocalColors.current
    var other by remember { mutableStateOf(false) }
    // A password is typed here: none of this is kept on the device, not even to turn the screen.
    var address by remember { mutableStateOf("") }
    var password by remember { mutableStateOf("") }
    var imapHost by remember { mutableStateOf("") }
    var imapPort by remember { mutableStateOf(IMAP_PORT) }
    var smtpHost by remember { mutableStateOf("") }
    var smtpPort by remember { mutableStateOf(SMTP_PORT) }
    var busy by remember { mutableStateOf(false) }
    var failed by remember { mutableStateOf(false) }
    var unlinking by remember { mutableStateOf<MailAccount?>(null) }

    fun put(
        command: Command,
        then: () -> Unit = {},
    ) {
        busy = true
        failed = false
        activity.graph.tell {
            ask(command) { reply ->
                busy = false
                if (reply.error == null) then() else failed = true
            }
        }
    }

    fun server(
        host: String,
        port: String,
    ) = buildJsonObject {
        put("host", host.trim())
        put("port", port.trim().toIntOrNull() ?: 0)
    }

    fun link() {
        val account =
            buildJsonObject {
                put("address", address.trim())
                put("password", password)
                if (other) {
                    put("imap", server(imapHost, imapPort))
                    put("smtp", server(smtpHost, smtpPort))
                }
            }
        put(PageCommands.addMailAccount(account), done)
    }

    val filled =
        address.isNotBlank() && password.isNotEmpty() && (!other || imapHost.isNotBlank() && smtpHost.isNotBlank())
    Column(Modifier.fillMaxSize()) {
        Header(w.apps["email"].orEmpty(), back, section = true)
        Listing(activity, state, "mailLink", 12) {
            item { Say(pages.linking_mailTitle, size = LetterSizes.s20, weight = FontWeight.SemiBold) }
            item { Say(pages.linking_mailNote, color = colors.muted) }
            items(accounts, key = { it.id }) { one ->
                Card {
                    Say(one.name, weight = FontWeight.SemiBold, lines = 1)
                    Say(one.address, size = LetterSizes.s13, color = colors.muted, lines = 1)
                    Button(pages.linking_unlink, { unlinking = one }, height = 44.dp)
                    one.error?.let {
                        Say(w.linking_errors[it] ?: it, size = LetterSizes.s13, color = colors.orangeInk)
                        Button(pages.linking_retry, { put(PageCommands.refreshMail()) }, look = Look.Quiet, height = 44.dp)
                    }
                }
            }
            if (state.watches) return@Listing
            item {
                Column(Modifier.fillMaxWidth(), Arrangement.spacedBy(8.dp)) {
                    if (failed) Failure(pages.linking_failed)
                    Label(pages.linking_mail)
                    Field(address, { address = it }, pages.linking_mail, Modifier.testTag("mailAddress"), keyboard = KeyboardType.Email)
                    Label(pages.linking_password)
                    Field(password, { password = it }, pages.linking_password, keyboard = KeyboardType.Password, hidden = true)
                    Label(pages.linking_passwordHelp)
                    if (other) {
                        Label(pages.linking_reading)
                        Field(imapHost, { imapHost = it }, pages.linking_host, keyboard = KeyboardType.Uri)
                        Field(imapPort, { imapPort = it }, pages.linking_port, keyboard = KeyboardType.Number)
                        Label(pages.linking_sending)
                        Field(smtpHost, { smtpHost = it }, pages.linking_host, keyboard = KeyboardType.Uri)
                        Field(smtpPort, { smtpPort = it }, pages.linking_port, keyboard = KeyboardType.Number)
                    }
                    Submit(if (busy) pages.linking_linking else pages.linking_link, ::link, enabled = filled && !busy)
                    Button(
                        if (other) pages.linking_back else pages.linking_other,
                        { other = !other },
                        Modifier.fillMaxWidth(),
                        Look.Quiet,
                    )
                }
            }
        }
    }
    unlinking?.let { one ->
        Confirm(
            Icons.trash,
            pages.linking_removeTitle(one.name),
            pages.linking_removeText,
            pages.linking_remove(one.name),
            { put(PageCommands.removeMailAccount(one.id)) },
            { unlinking = null },
        )
    }
}
