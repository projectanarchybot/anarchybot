// The chats of Telegram, WhatsApp, Slack and Discord, connected and tied from the app
// (web/src/settings/TelegramDialog.svelte, WhatsappDialog.svelte, ChatBotDialog.svelte and their
// parts). Registering the app of Slack or Discord at its company stays on the web.
package anarchy.app.screens

import anarchy.app.MainActivity
import anarchy.app.graph
import anarchy.app.ui.Button
import anarchy.app.ui.Confirm
import anarchy.app.ui.Entry
import anarchy.app.ui.LinkRow
import anarchy.app.ui.Look
import anarchy.app.ui.Say
import anarchy.app.ui.Sheet
import anarchy.app.ui.Submit
import anarchy.app.ui.Toggle
import anarchy.shared.contract.ChatCommands
import anarchy.shared.contract.ChatTied
import anarchy.shared.contract.Command
import anarchy.shared.contract.Notices
import anarchy.shared.contract.TelegramGroup
import anarchy.shared.generated.Icons
import anarchy.shared.generated.LetterSizes
import anarchy.shared.generated.PageWords
import anarchy.shared.look.BrandMark
import anarchy.shared.look.LocalColors
import anarchy.shared.look.LocalWords
import anarchy.shared.look.brandOf
import anarchy.shared.look.pageWords
import anarchy.shared.state.PageQuestions
import anarchy.shared.state.TeamState
import android.net.Uri
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.delay
import kotlinx.serialization.builtins.ListSerializer

/** How often the server is asked again while something done in a chat is awaited. */
private const val ASK_AGAIN_MS = 2000L

/** Where Telegram deletes a bot: there is no other way to do it. */
private const val DELETE_THERE = "https://t.me/BotFather?start=deletebot"

/** The chats by the names their companies give them. */
private val CHAT_NAMES = mapOf("telegram" to "Telegram", "whatsapp" to "WhatsApp", "slack" to "Slack", "discord" to "Discord")

private fun Notices.chat(way: String): ChatTied? =
    when (way) {
        "telegram" -> bot
        "whatsapp" -> number
        "slack" -> slackBot
        else -> discordBot
    }

private fun standsAt(
    pages: PageWords,
    way: String,
    link: ChatTied?,
): String {
    val name = CHAT_NAMES.getValue(way)
    val error = link?.error
    return when {
        link == null -> pages.notices_notConnected
        error != null ->
            when {
                way == "telegram" && error == "offline" -> pages.notices_errors_offline
                way == "telegram" -> pages.notices_errors_refused
                way == "whatsapp" && error == "offline" -> pages.notices_numberErrors_offline
                way == "whatsapp" -> pages.notices_numberErrors_refused
                error == "offline" -> pages.notices_appErrors_offline(name)
                else -> pages.notices_appErrors_refused(name)
            }
        link.tied -> pages.models_connected
        else -> pages.notices_waitingChat
    }
}

/** A row for each chat the person may connect or tie, opening what does it. */
@Composable
internal fun ChatRows(
    activity: MainActivity,
    state: TeamState,
    notices: Notices,
) {
    val pages = pageWords()
    val more = state.owns && state.advanced
    var open by rememberSaveable { mutableStateOf("") }
    val origin =
        activity.graph.session
            ?.server
            ?.origin
    CHAT_NAMES.forEach { (way, name) ->
        val link = notices.chat(way)
        val offered = link != null || if (way == "telegram") state.owns else more
        if (!offered) return@forEach
        // The app of Slack or Discord is registered at its company, which only the web walks through.
        val elsewhere = link == null && (way == "slack" || way == "discord")
        LinkRow(
            name,
            if (elsewhere) LocalWords.current.app_opensOnWeb else standsAt(pages, way, link),
            { if (elsewhere) origin?.let { open(activity, "$it/#/configuracoes/avisos") } else open = way },
            Modifier.testTag("chat-$way"),
            outside = elsewhere,
            lead = { BrandMark(brandOf(way), 28.dp) },
        )
    }
    val close = { open = "" }
    when (open) {
        "telegram" -> TelegramSheet(activity, state, notices, close)
        "whatsapp" -> WhatsappSheet(activity, state, notices.number, close)
        "slack", "discord" -> notices.chat(open)?.let { AppChatSheet(activity, state, open, it, close) }
    }
}

/** What a sheet of a chat asks of the server, one at a time, and why it was refused. */
private class ChatAsking(
    private val activity: MainActivity,
) {
    var failure by mutableStateOf("")
        private set
    var busy by mutableStateOf(false)
        private set

    fun change(
        command: Command,
        done: () -> Unit = {},
    ) {
        failure = ""
        busy = true
        activity.changeSettings(command, {
            failure = it
            busy = false
        }) {
            busy = false
            done()
        }
    }
}

@Composable
private fun chatAsking(activity: MainActivity) = remember { ChatAsking(activity) }

/** The screen turns by itself once the server has what was done in the chat. */
@Composable
private fun AskedAgain(activity: MainActivity) {
    LaunchedEffect(Unit) {
        while (true) {
            delay(ASK_AGAIN_MS)
            activity.graph.tell { read(PageQuestions.settings) }
        }
    }
}

@Composable
private fun SmallPrint(text: String) = Say(text, size = LetterSizes.s13, color = LocalColors.current.muted)

@Composable
private fun Status(text: String) = Say(text, Modifier.semantics { liveRegion = LiveRegionMode.Polite })

@Composable
private fun OpenButton(
    activity: MainActivity,
    label: String,
    address: String,
) = Button(label, { open(activity, address) }, Modifier.fillMaxWidth().testTag("openChat"))

/** A way out of the chat, asked about first. */
@Composable
private fun Removing(
    label: String,
    title: String,
    text: String,
    remove: () -> Unit,
) {
    var asked by rememberSaveable { mutableStateOf(false) }
    Button(label, { asked = true }, look = Look.Danger)
    if (asked) Confirm(Icons.trash, title, text, label, remove, { asked = false })
}

/** Ties a chat of Telegram or of WhatsApp by a link that carries the code: nobody copies it. */
@Composable
private fun Tie(
    activity: MainActivity,
    state: TeamState,
    way: String,
    link: ChatTied,
    asking: ChatAsking,
    chatting: String,
    address: String?,
    label: String,
) {
    val pages = pageWords()
    val newCode = { asking.change(if (way == "telegram") ChatCommands.newTelegramCode() else ChatCommands.newWhatsappCode()) }
    if (link.tied) {
        Tied(state, way, chatting, asking)
        return
    }
    AskedAgain(activity)
    // Whoever did not connect it has no code yet.
    LaunchedEffect(Unit) { if (!state.owns && link.code == null) newCode() }
    if (address != null && link.code != null) OpenButton(activity, label, address)
    Status(if (link.code != null) pages.notices_readyThere else pages.notices_codeGone)
    Button(pages.notices_newCode, { newCode() }, Modifier.fillMaxWidth(), enabled = !asking.busy)
}

@Composable
private fun Tied(
    state: TeamState,
    way: String,
    chatting: String,
    asking: ChatAsking,
) {
    val pages = pageWords()
    Status(chatting)
    // The owner disconnects everything instead.
    if (!state.owns) {
        Removing(pages.notices_untie, pages.notices_untieTitle, pages.notices_untieText) {
            asking.change(ChatCommands.untieChat(way))
        }
    }
}

@Composable
private fun TelegramSheet(
    activity: MainActivity,
    state: TeamState,
    notices: Notices,
    onClose: () -> Unit,
) {
    val w = LocalWords.current
    val pages = pageWords()
    val asking = chatAsking(activity)
    val bot = notices.bot
    val link = notices.link
    // Lives only while the sheet is open.
    var token by remember { mutableStateOf("") }
    // The bot that was just disconnected here, which Telegram still has.
    var removed by rememberSaveable { mutableStateOf("") }
    // A bot made by hand: the way where one touch is not offered, and a choice where it is.
    val byHand = bot == null && state.advanced
    // One touch is offered and there is no link to open: asking for one is what is left to do.
    val toPrepare = bot == null && link != null && link.phone == null
    val prepare = { asking.change(ChatCommands.linkTelegram(activity.graph.spoken())) }
    // The link is asked for at once, so that one touch opens Telegram.
    LaunchedEffect(Unit) { if (toPrepare) prepare() }

    Secret(activity)
    Sheet("Telegram", onClose) {
        Failure(asking.failure)
        if (bot == null) {
            if (removed.isNotEmpty()) {
                Status(pages.notices_deleteBot(removed))
                OpenButton(activity, pages.notices_deleteThere, DELETE_THERE)
            }
            if (link != null) {
                link.failed?.let { Failure(if (it == "away") pages.notices_linkFailed_away else pages.notices_linkFailed_expired) }
                link.phone?.let {
                    AskedAgain(activity)
                    OpenButton(activity, pages.notices_linkTelegram, it.open)
                    Status(pages.notices_linkSteps)
                }
                SmallPrint(pages.notices_linkTrust)
                if (toPrepare) {
                    val again = if (link.failed != null) pages.notices_linkAgain else pages.notices_linkTelegram
                    Submit(again, { prepare() }, enabled = !asking.busy)
                }
            } else if (!state.advanced) {
                Say(pages.notices_linkNotYet)
            }
            if (byHand) {
                if (link != null) Say(pages.notices_ownBot, weight = FontWeight.Medium)
                SmallPrint(pages.notices_tokenHelp)
                Labelled(pages.notices_token, token, { token = it }, keyboard = KeyboardType.Password, hidden = true)
                Submit(pages.notices_connect, {
                    asking.change(ChatCommands.connectTelegram(token.trim(), activity.graph.spoken())) { token = "" }
                }, enabled = token.isNotBlank() && !asking.busy)
            }
        } else {
            bot.error?.let { Failure(standsAt(pages, "telegram", bot)) }
            bot.phone?.let { OpenButton(activity, pages.chatPicture_open, it.open) }
            Tie(activity, state, "telegram", bot, asking, pages.notices_chatWith(bot.name), null, "")
            Groups(activity, state, bot.name)
        }
        SmallPrint(pages.notices_shown)
        if (bot != null && state.owns) {
            Removing(pages.notices_disconnect, pages.notices_disconnectTitle, pages.notices_disconnectText) {
                val name = bot.name
                asking.change(ChatCommands.disconnectTelegram()) { removed = name }
            }
        }
        Button(w.close, onClose, Modifier.fillMaxWidth())
    }
}

/** The groups the Telegram bot was put in: it answers only in the ones the person lets it. */
@Composable
private fun Groups(
    activity: MainActivity,
    state: TeamState,
    bot: String,
) {
    val w = LocalWords.current
    val pages = pageWords()
    val serializer = ListSerializer(TelegramGroup.serializer())
    val held = told(activity, ChatCommands.telegramGroups(), "telegramGroups", serializer)
    Say(pages.ties_groups_title, weight = FontWeight.SemiBold)
    SmallPrint(pages.ties_groups_help(bot))
    val groups = held.value ?: return
    Failure(held.answer.failure)
    if (groups.isEmpty()) SmallPrint(pages.ties_groups_none)
    groups.forEach { group ->
        Entry(group.title, "") {
            Toggle(group.title, group.allowed, state.participates) { on ->
                held.answer.failure = ""
                held.answer.ask(activity, w, ChatCommands.allowTelegramGroup(group.chat, on), "telegramGroups", serializer)
            }
        }
    }
}

@Composable
private fun WhatsappSheet(
    activity: MainActivity,
    state: TeamState,
    number: ChatTied?,
    onClose: () -> Unit,
) {
    val w = LocalWords.current
    val pages = pageWords()
    val asking = chatAsking(activity)
    // Live only while the sheet is open.
    var phoneId by remember { mutableStateOf("") }
    var token by remember { mutableStateOf("") }
    var secret by remember { mutableStateOf("") }

    Secret(activity)
    Sheet("WhatsApp", onClose) {
        Failure(asking.failure)
        if (number == null) {
            SmallPrint(pages.notices_numberHelp)
            Labelled(pages.notices_phoneId, phoneId, { phoneId = it }, keyboard = KeyboardType.Number)
            Labelled(pages.notices_accessKey, token, { token = it }, keyboard = KeyboardType.Password, hidden = true)
            Labelled(pages.notices_appSecret, secret, { secret = it }, keyboard = KeyboardType.Password, hidden = true)
            val ready = phoneId.isNotBlank() && token.isNotBlank() && secret.isNotBlank()
            Submit(pages.notices_connect, {
                val language = activity.graph.spoken()
                asking.change(ChatCommands.connectWhatsapp(phoneId.trim(), token.trim(), secret.trim(), language)) {
                    token = ""
                    secret = ""
                }
            }, enabled = ready && !asking.busy)
        } else {
            number.error?.let { Failure(standsAt(pages, "whatsapp", number)) }
            // WhatsApp takes the number as digits alone.
            val chat = number.code?.let { "https://wa.me/${number.number.filter(Char::isDigit)}?text=${Uri.encode(it)}" }
            val chatting = pages.notices_chatWithNumber(number.number)
            Tie(activity, state, "whatsapp", number, asking, chatting, chat, pages.notices_openWhatsapp)
            SettingUp(activity, number, asking)
        }
        SmallPrint(pages.notices_shownWhatsapp)
        if (number != null && state.owns) {
            Removing(pages.notices_disconnect, pages.notices_disconnectNumberTitle, pages.notices_disconnectNumberText) {
                asking.change(ChatCommands.disconnectWhatsapp())
            }
        }
        Button(w.close, onClose, Modifier.fillMaxWidth())
    }
}

/** How far the server got setting the number up, which only the owner is told. */
@Composable
private fun SettingUp(
    activity: MainActivity,
    number: ChatTied,
    asking: ChatAsking,
) {
    val pages = pageWords()
    val setup = number.setup ?: return
    when (setup.state) {
        "failed" -> {
            val why =
                when (setup.problem) {
                    "permission" -> pages.notices_setup_permission(setup.permission)
                    "noAddress" -> pages.notices_setup_problems_noAddress
                    "key" -> pages.notices_setup_problems_key
                    "account" -> pages.notices_setup_problems_account
                    "rejected" -> pages.notices_setup_problems_rejected
                    "unreachable" -> pages.notices_setup_problems_unreachable
                    else -> pages.notices_setup_problems_failed
                }
            Failure(why)
            Button(pages.pill_retry, { asking.change(ChatCommands.retryWhatsapp()) }, Modifier.fillMaxWidth(), enabled = !asking.busy)
        }

        "configuring" -> {
            AskedAgain(activity)
            Status(pages.notices_setup_configuring)
        }

        else -> Status(pages.notices_setup_ready)
    }
}

/** The bot of Slack or of Discord, tied by each person: they write to it and tap the number it sent. */
@Composable
private fun AppChatSheet(
    activity: MainActivity,
    state: TeamState,
    way: String,
    bot: ChatTied,
    onClose: () -> Unit,
) {
    val w = LocalWords.current
    val pages = pageWords()
    val asking = chatAsking(activity)
    val name = CHAT_NAMES.getValue(way)
    Sheet(name, onClose) {
        Failure(asking.failure)
        bot.error?.let { Failure(standsAt(pages, way, bot)) }
        if (bot.tied) {
            Tied(state, way, pages.notices_chatWith(bot.name), asking)
        } else {
            NumberToTap(activity, way, bot, asking)
        }
        SmallPrint(pages.notices_appShown(name))
        Button(w.close, onClose, Modifier.fillMaxWidth())
    }
}

@Composable
private fun NumberToTap(
    activity: MainActivity,
    way: String,
    bot: ChatTied,
    asking: ChatAsking,
) {
    val pages = pageWords()
    val name = CHAT_NAMES.getValue(way)
    val failed = bot.wait?.failed
    // The server waits while this is open, and is asked again where it forgot.
    LaunchedEffect(bot.wait == null) { if (bot.wait == null) asking.change(ChatCommands.awaitChat(way)) }
    DisposableEffect(way) {
        onDispose { activity.change(ChatCommands.endChatWait(way), {}) }
    }
    AskedAgain(activity)
    failed?.let {
        Failure(
            when (it) {
                "expired" -> pages.notices_tieFailed_expired
                "missed" -> pages.notices_tieFailed_missed
                "crowded" -> pages.notices_tieFailed_crowded
                "often" -> pages.notices_tieFailed_often
                else -> pages.notices_tieFailed_unsent
            },
        )
    }
    // The wait is over, and another only begins when asked.
    if (failed == "expired" || failed == "crowded") {
        Button(pages.pill_retry, { asking.change(ChatCommands.awaitChat(way)) }, Modifier.fillMaxWidth(), enabled = !asking.busy)
        return
    }
    if (failed == "often") return
    bot.open?.let { OpenButton(activity, pages.notices_openApp(name), it) }
    val numbers = bot.wait?.numbers.orEmpty()
    if (numbers.isEmpty()) {
        Status(if (bot.open != null) pages.notices_writeThere(bot.name) else pages.notices_findBot(bot.name, name))
        return
    }
    Status(pages.notices_tapNumber)
    Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(8.dp)) {
        numbers.forEach { number ->
            Button("$number", { asking.change(ChatCommands.pickChatNumber(way, number)) }, Modifier.weight(1f), enabled = !asking.busy)
        }
    }
}
