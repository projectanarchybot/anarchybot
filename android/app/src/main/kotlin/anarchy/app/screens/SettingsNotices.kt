// The section "Avisos": how much is told and where, the hours of silence, the sound at the end and the
// bots told of in their own way (web/src/settings/sections/Avisos.svelte and its cards).
package anarchy.app.screens

import anarchy.app.MainActivity
import anarchy.app.graph
import anarchy.app.notify.Alive
import anarchy.app.notify.Deliverer
import anarchy.app.ui.Button
import anarchy.app.ui.Card
import anarchy.app.ui.Divider
import anarchy.app.ui.Entry
import anarchy.app.ui.LinkRow
import anarchy.app.ui.Look
import anarchy.app.ui.Option
import anarchy.app.ui.Say
import anarchy.app.ui.Segmented
import anarchy.app.ui.Sheet
import anarchy.app.ui.Submit
import anarchy.app.ui.Switch
import anarchy.app.ui.Title
import anarchy.app.ui.Toggle
import anarchy.app.ui.timePicker
import anarchy.shared.contract.MineCommands
import anarchy.shared.contract.NoticeChoice
import anarchy.shared.contract.NoticeKinds
import anarchy.shared.contract.Notices
import anarchy.shared.contract.Quiet
import anarchy.shared.contract.ServerSettings
import anarchy.shared.contract.Trial
import anarchy.shared.contract.YouCommands
import anarchy.shared.generated.LetterSizes
import anarchy.shared.look.BotFace
import anarchy.shared.look.BrandMark
import anarchy.shared.look.LocalColors
import anarchy.shared.look.LocalWords
import anarchy.shared.look.brandOf
import anarchy.shared.look.named
import anarchy.shared.look.pageWords
import anarchy.shared.state.PageQuestions
import anarchy.shared.state.TeamState
import anarchy.shared.things.NOTICE_WAYS
import anarchy.shared.things.NoticeLevel
import anarchy.shared.things.levelOf
import android.Manifest
import android.content.pm.PackageManager
import android.os.Build
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import kotlinx.serialization.builtins.ListSerializer
import kotlinx.serialization.builtins.nullable
import java.time.ZoneId

private const val CUSTOM = "custom"
private val CHIMES = listOf("off", "bell", "drop", "ring")
private val ABOUTS = listOf("all", "waiting", "nothing")

@Composable
internal fun NoticesSection(
    activity: MainActivity,
    state: TeamState,
    settings: ServerSettings?,
    trial: NoticeTrial,
) {
    // What each channel is told is of the whole server.
    if (state.owns) {
        if (settings == null) Loading() else LevelCard(activity, settings.notices)
    }
    ChannelsCard(activity, state, settings?.notices, trial)
    Card(padding = 12.dp, spacing = 4.dp) {
        QuietRow(activity, toggle = true)
        Divider()
        SoundRow(activity, state)
        Divider()
        ExceptionsRow(activity, state)
    }
}

/** What was sent to try the channels with, which the bar of the page asks and the card of them says. */
internal class NoticeTrial {
    val answer = Answer<List<Trial>>()
    var asked by mutableStateOf(false)
    val sending get() = asked && answer.value == null && answer.failure.isEmpty()
}

@Composable
internal fun TrialButton(
    activity: MainActivity,
    trial: NoticeTrial,
) {
    val w = LocalWords.current
    val pages = pageWords()
    Button(
        if (trial.sending) pages.notices_testing else pages.notices_test,
        {
            trial.asked = true
            trial.answer.value = null
            trial.answer.failure = ""
            val serializer = ListSerializer(Trial.serializer())
            trial.answer.ask(activity, w, MineCommands.testNotices(activity.graph.spoken()), "trials", serializer)
        },
        Modifier.testTag("testNotices"),
        look = Look.Quiet,
        enabled = !trial.sending,
    )
}

private fun NoticeKinds.with(
    kind: String,
    on: Boolean,
) = when (kind) {
    "requests" -> copy(requests = on)
    "answers" -> copy(answers = on)
    "routines" -> copy(routines = on)
    "reminders" -> copy(reminders = on)
    else -> copy(limit = on)
}

private fun Notices.of(way: String) =
    when (way) {
        "telegram" -> telegram
        "whatsapp" -> whatsapp
        "slack" -> slack
        "discord" -> discord
        else -> push
    }

private fun Notices.with(
    way: String,
    kinds: NoticeKinds,
) = when (way) {
    "telegram" -> copy(telegram = kinds)
    "whatsapp" -> copy(whatsapp = kinds)
    "slack" -> copy(slack = kinds)
    "discord" -> copy(discord = kinds)
    else -> copy(push = kinds)
}

@Composable
private fun LevelCard(
    activity: MainActivity,
    told: Notices,
) {
    val w = LocalWords.current
    val pages = pageWords()
    // Shown at once, so that two touches in a row both hold; what the server says next takes its place.
    var chosen by remember(told) { mutableStateOf(told) }
    var failure by remember { mutableStateOf("") }
    // Opened by hand, the switches stay even when what they say is one of the levels.
    var byHand by rememberSaveable { mutableStateOf(false) }
    var way by rememberSaveable { mutableStateOf("push") }
    val level = if (byHand) null else levelOf(chosen)

    fun keep(
        of: String,
        kinds: NoticeKinds,
    ) {
        chosen = chosen.with(of, kinds)
        failure = ""
        activity.change(YouCommands.setNotices(of, kinds), { failure = it }) {
            activity.graph.tell { read(PageQuestions.settings) }
        }
    }
    Card(spacing = 4.dp) {
        Title(pages.settingsPage_groups["avisos"].orEmpty(), size = LetterSizes.s16)
        Failure(failure)
        NoticeLevel.entries.forEach { one ->
            Option(
                pages.notices_levels_name[one.key].orEmpty(),
                level == one,
                {
                    byHand = false
                    NOTICE_WAYS.forEach { keep(it, one.kinds) }
                },
                Modifier.testTag("level-${one.key}"),
                note = pages.notices_levels_detail[one.key].orEmpty(),
            )
        }
        Option(
            pages.notices_levels_name[CUSTOM].orEmpty(),
            level == null,
            { byHand = true },
            Modifier.testTag("level-$CUSTOM"),
            note = pages.notices_levels_detail[CUSTOM].orEmpty(),
        )
        if (level != null) return@Card
        // A third way does not fit: only the first chat connected has switches of its own here.
        val chat =
            when {
                told.bot != null -> "telegram" to "Telegram"
                told.number != null -> "whatsapp" to "WhatsApp"
                told.slackBot != null -> "slack" to "Slack"
                told.discordBot != null -> "discord" to "Discord"
                else -> null
            }
        val shown = if (way == chat?.first) way else "push"
        if (chat != null) {
            Segmented(pages.notices_way, listOf("push" to w.app_onThisPhone, chat), shown, { way = it })
        }
        val kinds = chosen.of(shown)
        listOf(
            Triple("requests", pages.notices_requests, pages.notices_requestsNote) to kinds.requests,
            Triple("answers", pages.notices_answers, pages.notices_answersNote) to kinds.answers,
            Triple("routines", pages.notices_routines, pages.notices_routinesNote) to kinds.routines,
            Triple("reminders", pages.notices_reminders, pages.notices_remindersNote) to kinds.reminders,
            Triple("limit", pages.notices_limit, pages.notices_limitNote) to kinds.limit,
        ).forEach { (kind, on) ->
            val (key, name, note) = kind
            Switch(name, on, note) {
                byHand = true
                keep(shown, chosen.of(shown).with(key, it))
            }
        }
    }
}

/** This phone first, and then the chats, which are connected on the web. */
@Composable
private fun ChannelsCard(
    activity: MainActivity,
    state: TeamState,
    notices: Notices?,
    trial: NoticeTrial,
) {
    val pages = pageWords()
    Card {
        Title(pages.settingsPage_groups["onde"].orEmpty(), size = LetterSizes.s16)
        OnThisPhone(activity)
        val origin =
            activity.graph.session
                ?.server
                ?.origin
        if (notices != null && origin != null) {
            val more = state.owns && state.advanced
            val opens = LocalWords.current.app_opensOnWeb
            listOf(
                Triple("Telegram", notices.bot, state.owns || notices.bot != null),
                Triple("WhatsApp", notices.number, more || notices.number != null),
                Triple("Slack", notices.slackBot, more || notices.slackBot != null),
                Triple("Discord", notices.discordBot, more || notices.discordBot != null),
            ).filter { it.third }.forEach { (name, link) ->
                // With something wrong, or not yet tied, the web says what: here only that it opens there.
                val stands =
                    when {
                        link == null -> pages.notices_notConnected
                        link.tied && link.error == null -> pages.models_connected
                        else -> opens
                    }
                LinkRow(
                    name,
                    stands,
                    { open(activity, "$origin/#/configuracoes/avisos") },
                    Modifier.testTag("chat-${name.lowercase()}"),
                    outside = true,
                    lead = { BrandMark(brandOf(name.lowercase()), 28.dp) },
                )
            }
        }
        if (state.participates) TellRow(activity)
        TrialSaid(trial)
    }
}

@Composable
private fun TrialSaid(trial: NoticeTrial) {
    val pages = pageWords()
    Failure(trial.answer.failure)
    val trials = trial.answer.value ?: return
    // Said as it arrives, to who does not see it.
    Column(Modifier.semantics { liveRegion = LiveRegionMode.Polite }) {
        trials.forEach { one ->
            // The web calls "here" a browser, which this phone is not.
            val where =
                when {
                    one.way != "push" -> pages.notices_places[one.way].orEmpty()
                    one.here -> pages.notices_thisPhone.lowercase()
                    else -> pages.notices_places["other"].orEmpty()
                }
            val why = one.why
            if (why == null) {
                Say(pages.notices_arrived(where), size = LetterSizes.s13, color = LocalColors.current.muted)
            } else {
                Failure(pages.notices_missed(where, pages.notices_missedWhy[why].orEmpty()))
            }
        }
    }
}

@Composable
private fun OnThisPhone(activity: MainActivity) {
    val w = LocalWords.current
    val choices = activity.graph.choices
    val muted = LocalColors.current.muted
    var denied by remember { mutableStateOf(false) }
    val deliverer = remember(choices.notices) { Deliverer.name(activity) }
    val pages = pageWords()
    // Turned on, it says who delivers, or that nobody on this phone can.
    val stands = if (choices.notices) deliverer?.let(w::app_noticesBy) ?: w.app_noticesNone else pages.notices_off
    if (denied) Refused(w.app_noticesDenied)

    fun turnOn() {
        choices.notices(true)
        Deliverer.register(activity)
    }
    val permission =
        rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) { granted ->
            denied = !granted
            if (granted) turnOn()
        }

    fun ask(then: () -> Unit) {
        val granted =
            Build.VERSION.SDK_INT < Build.VERSION_CODES.TIRAMISU ||
                activity.checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) == PackageManager.PERMISSION_GRANTED
        if (granted) then() else permission.launch(Manifest.permission.POST_NOTIFICATIONS)
    }
    Switch(pages.notices_thisPhone, choices.notices, stands) { on ->
        if (on) {
            ask(::turnOn)
        } else {
            choices.notices(false)
            Deliverer.unregister(activity)
        }
    }
    Switch(w.app_noticesKeep, choices.keepOpen) { on ->
        choices.keepOpen(on)
        if (on) ask { Alive.start(activity) } else Alive.stop(activity)
    }
    Say(w.app_noticesKeepNote, size = LetterSizes.s13, color = muted)
}

/** The hours of silence, as they stand among the suggestions. */
@Composable
internal fun QuietCard(activity: MainActivity) = Card { QuietRow(activity, toggle = false) }

/** With `toggle` they are turned on and off here, and a touch on the words changes them. */
@Composable
private fun QuietRow(
    activity: MainActivity,
    toggle: Boolean,
) {
    val w = LocalWords.current
    val pages = pageWords()
    val told = told(activity, YouCommands.quiet(), "quiet", Quiet.serializer().nullable)
    if (!told.came) return
    val quiet = told.value
    var changing by rememberSaveable { mutableStateOf(false) }
    // A night, every day, where the phone is.
    val night = Quiet("22:00", "07:00", ZoneId.systemDefault().id, (1..7).toList())

    fun keep(set: Quiet) {
        told.answer.failure = ""
        told.answer.ask(activity, w, YouCommands.quiet(set), "quiet", Quiet.serializer().nullable)
    }
    val detail = quiet?.let { pages.offering_quietDetail(it.from, it.to) } ?: pages.offering_quietOff
    val change = { changing = true }
    Failure(told.answer.failure)
    Box(Modifier.testTag("changeQuiet")) {
        Entry(pages.offering_quiet, detail, open = change.takeIf { toggle }, end = {
            if (toggle) {
                // No day at all is how the server is told that there are none.
                Toggle(pages.offering_quiet, quiet != null, enabled = true) { on ->
                    keep(if (on) night else (quiet ?: night).copy(days = emptyList()))
                }
            } else {
                Button(pages.settingsPage_change, change, Modifier.described("${pages.settingsPage_change}: ${pages.offering_quiet}"))
            }
        })
    }
    if (!changing) return
    val kept = quiet ?: night
    var from by rememberSaveable { mutableStateOf(kept.from) }
    var to by rememberSaveable { mutableStateOf(kept.to) }
    val close = { changing = false }
    Sheet(pages.offering_quiet, close) {
        listOf(
            Triple(pages.offering_quietFrom, from, timePicker(from) { from = it }),
            Triple(pages.offering_quietTo, to, timePicker(to) { to = it }),
        ).forEach { (label, time, pick) ->
            Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(12.dp), Alignment.CenterVertically) {
                Say(label, Modifier.weight(1f))
                Button(time, pick, height = 44.dp)
            }
        }
        Submit(w.form_save, {
            keep(kept.copy(from = from, to = to))
            close()
        })
    }
}

/** The sound heard when a bot finishes, the same on every device of the person. */
@Composable
private fun SoundRow(
    activity: MainActivity,
    state: TeamState,
) {
    val pages = pageWords()
    val way = state.arranged.way
    // Marked at once; what the server keeps takes its place.
    var chosen by remember(way) { mutableStateOf(if (way.sounds) way.sound ?: "bell" else "off") }
    var failure by remember { mutableStateOf("") }
    var changing by rememberSaveable { mutableStateOf(false) }
    val name = pages.settingsPage_groups["som"].orEmpty()
    Failure(failure)
    LinkRow(name, pages.notices_chimes[chosen].orEmpty(), { changing = true }, Modifier.testTag("changeSound"))
    if (!changing) return
    Sheet(pages.settingsPage_groups["som"].orEmpty(), { changing = false }) {
        CHIMES.forEach { chime ->
            Option(pages.notices_chimes[chime].orEmpty(), chosen == chime, {
                chosen = chime
                failure = ""
                activity.change(YouCommands.sound(chime.takeIf { it != "off" }), { failure = it })
                changing = false
            }, Modifier.testTag("chime-$chime"))
        }
    }
}

/** The bots a person is told of in their own way, whatever the channels say. */
@Composable
private fun ExceptionsRow(
    activity: MainActivity,
    state: TeamState,
) {
    val w = LocalWords.current
    val pages = pageWords()
    val colors = LocalColors.current
    val serializer = ListSerializer(NoticeChoice.serializer())
    val told = told(activity, YouCommands.noticeChoices(), "noticeChoices", serializer)
    val choices = told.value ?: return
    // Null with the sheet closed, empty for one being added.
    var open by rememberSaveable { mutableStateOf<String?>(null) }
    var listed by rememberSaveable { mutableStateOf(false) }
    var failure by remember { mutableStateOf("") }
    val own = choices.mapNotNull { choice -> state.bots.find { it.id == choice.agentId }?.let { it to choice } }

    Failure(failure)
    LinkRow(
        pages.settingsPage_groups["excecoes"].orEmpty(),
        w.app_exceptionsCount(own.size),
        { listed = true },
        Modifier.testTag("changeExceptions"),
    )
    if (listed) {
        Sheet(pages.settingsPage_groups["excecoes"].orEmpty(), { listed = false }) {
            own.forEach { (bot, choice) ->
                LinkRow(
                    bot.name,
                    pages.inside_aboutNames[choice.about].orEmpty(),
                    { open = bot.id },
                    lead = { BotFace(bot.shape, colors.named(bot.color), size = 32.dp) },
                )
            }
            if (own.size < state.bots.size) {
                Button(pages.notices_exceptions_add, { open = "" }, Modifier.fillMaxWidth().testTag("addException"))
            }
        }
    }
    val editing = open ?: return
    val kept = choices.find { it.agentId == editing }
    val others = state.bots.filter { bot -> choices.none { it.agentId == bot.id } }
    var botId by rememberSaveable(editing) { mutableStateOf(editing.ifEmpty { others.firstOrNull()?.id.orEmpty() }) }
    var about by rememberSaveable(editing) { mutableStateOf(kept?.about ?: "waiting") }

    fun send(exception: Boolean) {
        failure = ""
        val command = YouCommands.setNoticeChoice(botId, if (exception) about else "all", exception)
        activity.change(command, { failure = it }) {
            told.answer.ask(activity, w, YouCommands.noticeChoices(), "noticeChoices", serializer)
        }
        open = null
    }
    Sheet(kept?.let { state.agent(it.agentId).name } ?: pages.notices_exceptions_add, { open = null }) {
        if (kept == null) {
            Title(pages.notices_exceptions_bot, size = LetterSizes.s16)
            others.forEach { bot ->
                Option(bot.name, botId == bot.id, { botId = bot.id }) {
                    BotFace(bot.shape, colors.named(bot.color), size = 28.dp)
                }
            }
        }
        Segmented(pages.inside_about, ABOUTS.map { it to pages.inside_aboutNames[it].orEmpty() }, about, { about = it })
        Say(pages.inside_aboutNote, size = LetterSizes.s13, color = colors.muted)
        Submit(w.form_save, { send(true) }, enabled = botId.isNotEmpty())
        if (kept != null) {
            Button(pages.notices_exceptions_remove, { send(false) }, Modifier.fillMaxWidth(), Look.Quiet)
        }
    }
}
