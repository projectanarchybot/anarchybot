// One message and the reply to it, and the sheet that writes a new one (web/src/mail: Letter, Reply
// and Compose).
package anarchy.app.screens

import anarchy.app.MainActivity
import anarchy.app.graph
import anarchy.app.ui.Button
import anarchy.app.ui.Card
import anarchy.app.ui.Choice
import anarchy.app.ui.Confirm
import anarchy.app.ui.Field
import anarchy.app.ui.Header
import anarchy.app.ui.IconButton
import anarchy.app.ui.Look
import anarchy.app.ui.Menu
import anarchy.app.ui.NameSheet
import anarchy.app.ui.Option
import anarchy.app.ui.Say
import anarchy.app.ui.Sheet
import anarchy.app.ui.Submit
import anarchy.app.ui.whenOf
import anarchy.shared.contract.Commands
import anarchy.shared.contract.Frame
import anarchy.shared.contract.MailAccount
import anarchy.shared.contract.MailDraft
import anarchy.shared.contract.MailMessage
import anarchy.shared.contract.PageCommands
import anarchy.shared.generated.Icons
import anarchy.shared.generated.LetterSizes
import anarchy.shared.generated.Words
import anarchy.shared.look.BotFace
import anarchy.shared.look.LocalColors
import anarchy.shared.look.LocalWords
import anarchy.shared.look.named
import anarchy.shared.look.pageWords
import anarchy.shared.state.PageQuestions
import anarchy.shared.state.Session
import anarchy.shared.state.TeamState
import anarchy.shared.things.CHASE_DAYS
import anarchy.shared.things.addressOf
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.longOrNull
import kotlinx.serialization.json.put

private const val TEXT_MOST = 100_000

internal fun draftId(made: JsonElement): String? = ((made as? JsonObject)?.get("id") as? JsonPrimitive)?.contentOrNull

/** Writes a new draft and sends it: `made` is told its id once kept, `done` why it did not go, if so. */
internal fun Session.sendNewDraft(
    draft: JsonObject,
    chaseDays: Int?,
    w: Words,
    made: (String) -> Unit,
    done: (String?) -> Unit,
) {
    fun said(reply: Frame.Reply) = w.refusal[reply.reason] ?: reply.reason.orEmpty()
    ask(PageCommands.putMailDraft(draft)) { answer ->
        val kept = answer.body["mailDraft"] as? JsonObject
        val id = kept?.let(::draftId)
        val changedAt = (kept?.get("changedAt") as? JsonPrimitive)?.longOrNull
        if (id == null || changedAt == null) {
            done(said(answer))
        } else {
            made(id)
            ask(Commands.sendMailDraft(id, changedAt, chaseDays)) { sent -> done(if (sent.error == null) null else said(sent)) }
        }
    }
}

/** `id` is that of a message that arrived, or of a draft. */
@Composable
fun LetterScreen(
    activity: MainActivity,
    state: TeamState,
    way: Way,
    id: String,
) {
    val pages = pageWords()
    val colors = LocalColors.current
    val mail = mailOf(activity, state)
    val draft = mail.drafts.find { it.id == id || it.answers == id }
    val messageId =
        if (draft != null) {
            draft.answers
        } else {
            mail.inbox
                ?.messages
                ?.find { it.id == id }
                ?.id
        }
    val head = mail.inbox?.messages?.find { it.id == messageId }
    val asked = messageId?.let(PageQuestions::mailMessage)
    LaunchedEffect(messageId, state.workspace?.mailRev) {
        if (asked != null) activity.graph.tell { read(asked) }
    }
    val message = asked?.let { state.readAs(it.name, MailMessage.serializer()) }
    var options by remember { mutableStateOf(false) }
    var moving by rememberSaveable { mutableStateOf(false) }
    var leaving by rememberSaveable { mutableStateOf(false) }

    fun sort(to: String) {
        val of = messageId ?: return
        activity.graph.tell { write(PageCommands.sortMail(of, to)) }
        way.back()
    }

    Column(Modifier.fillMaxSize()) {
        Header(head?.subject ?: draft?.subject.orEmpty(), way::back, section = true) {
            if (head != null && state.participates) IconButton(Icons.ellipsis, pages.mailPage_more, { options = true })
        }
        Listing(activity, state, "letter", 12) {
            message?.let { read ->
                item {
                    val from = read.from.name.ifEmpty { read.from.address }
                    Say("$from, ${whenOf(read.at)}", size = LetterSizes.s13, color = colors.muted)
                }
                item { Say(read.text, size = LetterSizes.s16) }
                if (read.cut) item { Say(pages.mailPage_cut, size = LetterSizes.s13, color = colors.muted) }
                if (read.attachments.isNotEmpty()) {
                    item {
                        Say(pages.mailPage_files(read.attachments.joinToString(", ")), size = LetterSizes.s13, color = colors.muted)
                    }
                }
            }
            if (draft != null) {
                item(key = draft.id) { Reply(activity, state, draft, way::back) }
            } else if (head != null && state.participates) {
                item {
                    Button(pages.mailPage_reply, {
                        activity.graph.tell { ask(PageCommands.putMailDraft(buildJsonObject { put("replyTo", head.id) })) {} }
                    }, Modifier.fillMaxWidth().testTag("replyMail"))
                }
            }
        }
    }
    if (options && head != null) {
        val choices =
            listOfNotNull(
                Choice(pages.mailPage_archive, Icons.archive) { sort("archive") },
                Choice(pages.mailPage_move, Icons.folder) { moving = true },
                Choice(pages.mailPage_leaveOne, Icons.mail) { leaving = true }.takeIf { head.unsubscribe },
            )
        Menu(head.subject, choices, { options = false })
    }
    if (moving) NameSheet(pages.mailPage_folder, "", { moving = false }) { sort(it) }
    if (leaving && head != null) {
        Confirm(
            Icons.mail,
            pages.mailPage_leaveOneTitle(head.from.name),
            pages.mailPage_leaveText,
            pages.mailPage_leaveConfirm,
            { activity.graph.tell { write(PageCommands.unsubscribeMail(head.id)) } },
            { leaving = false },
        )
    }
}

/** The reply ready: it is read, changed, and goes only when the person sends it. */
@Composable
private fun Reply(
    activity: MainActivity,
    state: TeamState,
    draft: MailDraft,
    sent: () -> Unit,
) {
    val pages = pageWords()
    val colors = LocalColors.current
    var edited by rememberSaveable { mutableStateOf<String?>(null) }
    var over by rememberSaveable { mutableStateOf(draft.changedAt) }
    var asked by rememberSaveable { mutableStateOf(-1L) }
    var dropping by rememberSaveable { mutableStateOf(false) }
    var busy by remember { mutableStateOf(false) }
    var failed by remember { mutableStateOf("") }
    val w = LocalWords.current
    val text = edited ?: draft.text
    val conflict = edited != null && over != draft.changedAt && edited != draft.text
    val bot = draft.agentId?.let(state::agent)
    val writing = asked == draft.changedAt
    val reply = draft.answers != null

    fun put(words: String) =
        PageCommands.putMailDraft(
            buildJsonObject {
                put("id", draft.id)
                put("text", words)
            },
        )

    // What was typed is kept when the person leaves.
    val last = rememberUpdatedState(if (!conflict && text != draft.text) text else null)
    DisposableEffect(draft.id) {
        onDispose { last.value?.let { words -> activity.graph.tell { ask(put(words)) {} } } }
    }

    fun send() {
        busy = true
        failed = ""
        val chase = if (reply) null else CHASE_DAYS

        fun go(changedAt: Long) =
            activity.graph.tell {
                ask(Commands.sendMailDraft(draft.id, changedAt, chase)) { answer ->
                    busy = false
                    if (answer.error == null) sent() else failed = w.refusal[answer.reason] ?: answer.reason
                }
            }

        // What goes is what is on the screen.
        if (text == draft.text) {
            go(draft.changedAt)
        } else {
            activity.graph.tell {
                ask(put(text)) { answer ->
                    val made = (answer.body["mailDraft"] as? JsonObject)?.get("changedAt") as? JsonPrimitive
                    made?.longOrNull?.let(::go) ?: run { busy = false }
                }
            }
        }
    }

    fun request(words: (String, String) -> String) {
        val conversation = draft.conversationId ?: return
        val name = bot?.name ?: return
        asked = draft.changedAt
        edited = null
        activity.graph.tell { send(conversation, words(name, draft.id)) }
    }

    Card {
        Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(12.dp), Alignment.CenterVertically) {
            bot?.let { BotFace(it.shape, colors.named(it.color), size = 36.dp) }
            Column(Modifier.weight(1f)) {
                Say(bot?.let { pages.mailPage_wrote(it.name) } ?: pages.mailPage_yours, weight = FontWeight.SemiBold)
                val to = draft.to.joinToString(", ", transform = ::addressOf)
                Say(pages.mailPage_to(to), size = LetterSizes.s13, color = colors.muted, lines = 2)
            }
        }
        if (!reply) Say(draft.subject, size = LetterSizes.s13, color = colors.muted)
        if (conflict) {
            Meanwhile(pages.mailPage_changedNote, pages.mailPage_text, draft.text, text, { over = draft.changedAt }) {
                edited = null
            }
        }
        if (state.participates) {
            Field(
                text,
                {
                    if (edited == null) over = draft.changedAt
                    edited = it.take(TEXT_MOST)
                },
                pages.mailPage_text,
                Modifier.testTag("replyText"),
                lines = 6,
            )
        } else {
            Say(text)
        }
        if (writing) bot?.let { Say(pages.mailPage_writing(it.name), size = LetterSizes.s13, color = colors.muted) }
        Failure(failed)
        if (!state.participates) return@Card
        if (bot != null && draft.conversationId != null) {
            Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(8.dp)) {
                Button(pages.mailPage_shorter, { request(pages::mailPage_askShorter) }, height = 44.dp)
                Button(pages.mailPage_formal, { request(pages::mailPage_askFormal) }, height = 44.dp)
            }
        }
        Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(8.dp)) {
            Button(if (reply) pages.mailPage_drop else pages.mailPage_discard, { dropping = true }, Modifier.weight(1f))
            Button(
                pages.mailPage_send,
                ::send,
                Modifier.weight(1f).testTag("sendMail"),
                Look.Strong,
                enabled = !conflict && !busy && text.isNotBlank(),
            )
        }
    }
    if (dropping) {
        Confirm(
            Icons.trash,
            pages.mailPage_dropTitle,
            pages.mailPage_dropText,
            pages.mailPage_dropConfirm,
            {
                activity.graph.tell { write(PageCommands.removeMailDraft(draft.id)) }
                sent()
            },
            { dropping = false },
        )
    }
}

@Composable
fun Compose(
    activity: MainActivity,
    accounts: List<MailAccount>,
    account: String?,
    onClose: () -> Unit,
) {
    val w = LocalWords.current
    val pages = pageWords()
    var from by rememberSaveable { mutableStateOf(account ?: accounts.first().id) }
    var to by rememberSaveable { mutableStateOf("") }
    var subject by rememberSaveable { mutableStateOf("") }
    var text by rememberSaveable { mutableStateOf("") }
    // Kept once made, so that a second try does not leave a copy behind.
    var made by rememberSaveable { mutableStateOf<String?>(null) }
    var busy by remember { mutableStateOf(false) }
    var failed by remember { mutableStateOf("") }

    fun send() {
        busy = true
        failed = ""
        val people = to.split(',', ';').map { it.trim() }.filter { it.isNotEmpty() }
        val draft =
            buildJsonObject {
                made?.let { put("id", it) }
                put("account", from)
                put("to", buildJsonArray { people.forEach { add(JsonPrimitive(it)) } })
                put("subject", subject)
                put("text", text)
            }
        activity.graph.tell {
            sendNewDraft(draft, CHASE_DAYS, w, { made = it }) { failure ->
                busy = false
                if (failure == null) onClose() else failed = failure
            }
        }
    }

    Sheet(pages.mailPage_sendTitle, onClose) {
        if (accounts.size > 1) {
            Label(pages.mailPage_account)
            accounts.forEach { one -> Option(one.name, one.id == from, { from = one.id }) }
        }
        Label(pages.mailPage_toField)
        Field(to, { to = it }, pages.mailPage_toField, Modifier.testTag("mailTo"), keyboard = KeyboardType.Email)
        Label(pages.mailPage_subject)
        Field(subject, { subject = it }, pages.mailPage_subject)
        Label(pages.mailPage_text)
        Field(text, { text = it.take(TEXT_MOST) }, pages.mailPage_text, lines = 6)
        Failure(failed)
        Submit(pages.mailPage_send, ::send, enabled = !busy && to.isNotBlank() && text.isNotBlank())
    }
}
