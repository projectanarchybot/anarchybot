// What the form of a routine asks, part by part (web/src/routines/WhenPicker.svelte,
// RoutineRules.svelte, WatchFields.svelte and RunList.svelte).
package anarchy.app.screens

import anarchy.app.MainActivity
import anarchy.app.graph
import anarchy.app.ui.Button
import anarchy.app.ui.Card
import anarchy.app.ui.CodeBlock
import anarchy.app.ui.Field
import anarchy.app.ui.Pick
import anarchy.app.ui.Say
import anarchy.app.ui.Segmented
import anarchy.app.ui.Switch
import anarchy.app.ui.dayPicker
import anarchy.app.ui.shortDay
import anarchy.app.ui.timePicker
import anarchy.app.ui.took
import anarchy.shared.contract.Check
import anarchy.shared.contract.Flow
import anarchy.shared.contract.Item
import anarchy.shared.contract.Price
import anarchy.shared.contract.Routine
import anarchy.shared.contract.Run
import anarchy.shared.contract.When
import anarchy.shared.contract.Wire
import anarchy.shared.generated.LetterSizes
import anarchy.shared.generated.PageWords
import anarchy.shared.generated.Words
import anarchy.shared.look.BotFace
import anarchy.shared.look.LocalColors
import anarchy.shared.look.LocalWords
import anarchy.shared.look.inkOf
import anarchy.shared.look.named
import anarchy.shared.look.pageWords
import anarchy.shared.state.PageQuestions
import anarchy.shared.state.TeamState
import anarchy.shared.things.WATCHED
import anarchy.shared.things.startOf
import anarchy.shared.things.typedAmount
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.selection.toggleable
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
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import kotlinx.serialization.builtins.ListSerializer
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.jsonPrimitive
import java.time.LocalDate
import java.time.format.TextStyle
import java.util.Locale

private val INTERVALS = listOf(15, 30, 60, 120, 240, 360, 720, 1440)
private const val MONTH_DAYS = 31
private const val AHEAD_DAYS = 30L
private const val LOOK_FOR_MOST = 120

/** The name and the task of a ready one, by its key. */
internal fun exampleWords(
    pages: PageWords,
    key: String,
): Pair<String, String> =
    mapOf(
        "morning" to (pages.routinesPage_examples_morning_name to pages.routinesPage_examples_morning_task),
        "month" to (pages.routinesPage_examples_month_name to pages.routinesPage_examples_month_task),
        "menu" to (pages.routinesPage_examples_menu_name to pages.routinesPage_examples_menu_task),
        "mail" to (pages.routinesPage_examples_mail_name to pages.routinesPage_examples_mail_task),
        "bills" to (pages.routinesPage_examples_bills_name to pages.routinesPage_examples_bills_task),
        "night" to (pages.routinesPage_examples_night_name to pages.routinesPage_examples_night_task),
        "week" to (pages.routinesPage_examples_week_name to pages.routinesPage_examples_week_task),
        "meetings" to (pages.routinesPage_examples_meetings_name to pages.routinesPage_examples_meetings_task),
        "news" to (pages.routinesPage_examples_news_name to pages.routinesPage_examples_news_task),
        "study" to (pages.routinesPage_examples_study_name to pages.routinesPage_examples_study_task),
        "words" to (pages.routinesPage_examples_words_name to pages.routinesPage_examples_words_task),
    ).getValue(key)

/** What a sentence made a routine of, as it is read before being used. */
internal fun toldOf(
    w: Words,
    pages: PageWords,
    form: JsonObject,
): Told? {
    val at = form["when"]?.let { Wire.decodeFromJsonElement(When.serializer(), it) } ?: return null
    val agent = form["agentId"]?.jsonPrimitive?.content.orEmpty()
    return Told(agent, describeWhen(w, pages, at), form["name"]?.jsonPrimitive?.content.orEmpty())
}

/** Who does it, of the bots of the team. One already chosen stays in the list after it retired. */
@Composable
internal fun BotPick(
    state: TeamState,
    name: String,
    chosen: String,
    choose: (String) -> Unit,
) {
    val gone = state.agent(chosen).takeIf { one -> chosen.isNotEmpty() && state.bots.none { it.id == one.id } }
    val bots = (state.bots + listOfNotNull(gone)).map { it.id to it.name }
    val colors = LocalColors.current
    val face: (@Composable () -> Unit)? =
        if (chosen.isEmpty()) {
            null
        } else {
            {
                val bot = state.agent(chosen)
                BotFace(bot.shape, colors.named(bot.color), size = 24.dp)
            }
        }
    Pick(name, bots, chosen, unchosen = pageWords().chooseBot, lead = face, choose = choose)
}

@Composable
private fun Named(text: String) = Say(text, weight = FontWeight.Medium)

@Composable
internal fun RoutineBody(
    activity: MainActivity,
    state: TeamState,
    draft: Routine,
    change: (Routine) -> Unit,
) {
    val pages = pageWords()
    LaunchedEffect(Unit) { activity.graph.tell { read(PageQuestions.flows) } }
    val flows =
        remember(state.read["flows"]) { state.readAs("flows", ListSerializer(Flow.serializer())).orEmpty().filterNot { it.proposed } }
    val flow = draft.flowId
    // A watch is told by a bot: it runs no flow.
    if (draft.watch == null) {
        Named(pages.routinesPage_target)
        Segmented(
            pages.routinesPage_target,
            listOf("agent" to pages.routinesPage_targets_agent, "flow" to pages.routinesPage_targets_flow),
            if (flow == null) "agent" else "flow",
            { target ->
                // A flow always tells how it ended.
                change(
                    if (target == "flow") {
                        draft.copy(flowId = flows.firstOrNull()?.id.orEmpty(), onlyNews = false)
                    } else {
                        draft.copy(flowId = null)
                    },
                )
            },
        )
    } else if (draft.check != null) {
        WatchPart(draft, change)
    }
    if (flow != null) {
        Named(pages.routinesPage_flow)
        val options = flows.map { it.id to it.name }.ifEmpty { listOf("" to pages.routinesPage_noFlows) }
        Pick(pages.routinesPage_flow, options, flow) { change(draft.copy(flowId = it)) }
    } else {
        Named(pages.routinesPage_who)
        BotPick(state, pages.routinesPage_who, draft.agentId) { change(draft.copy(agentId = it)) }
    }
    val asked = if (flow != null) pages.routinesPage_request else pages.routinesPage_task
    Named(asked)
    Field(draft.task, {
        change(draft.copy(task = it))
    }, pages.routinesPage_taskPlaceholder, Modifier.fillMaxWidth().testTag("routineTask"), lines = 3)
    Named(pages.routinesPage_when)
    WhenPart(draft.`when`) { change(draft.copy(`when` = it)) }
    Named(pages.routinesPage_where)
    Pick(
        pages.routinesPage_where,
        listOf("same" to pages.routinesPage_places_same, "new" to pages.routinesPage_places_new),
        draft.where,
    ) { change(draft.copy(where = it)) }
    Rules(activity, state, draft, change)
}

@Composable
private fun WhenPart(
    at: When,
    change: (When) -> Unit,
) {
    val w = LocalWords.current
    val pages = pageWords()
    val colors = LocalColors.current
    Segmented(
        pages.routinesPage_when,
        listOf(
            "clock" to pages.routinesPage_kinds_clock,
            "every" to pages.routinesPage_kinds_every,
            "call" to pages.routinesPage_kinds_call,
        ),
        at.kind,
        { change(startOf(it)) },
    )
    when (at.kind) {
        "clock" -> {
            val monthly = at.monthDay != null
            FlowRow(
                Modifier.fillMaxWidth().alpha(if (monthly) 0.4f else 1f),
                Arrangement.spacedBy(2.dp),
            ) {
                (1..7).forEach { day ->
                    val on = day in at.days
                    val name =
                        java.time.DayOfWeek
                            .of(day)
                            .getDisplayName(TextStyle.FULL, Locale.forLanguageTag(w.language))
                    Box(
                        Modifier
                            .size(48.dp)
                            .toggleable(on, enabled = !monthly, role = Role.Checkbox) { checked ->
                                change(at.copy(days = if (checked) (at.days + day).sorted() else at.days - day))
                            }.semantics { contentDescription = name },
                        Alignment.Center,
                    ) {
                        Box(
                            Modifier.size(40.dp).clip(CircleShape).background(if (on) colors.strong else colors.field),
                            Alignment.Center,
                        ) { Say(w.dayLetter(day), size = LetterSizes.s12, color = if (on) colors.onStrong else colors.muted) }
                    }
                }
            }
            val pickTime = timePicker(at.at) { change(at.copy(at = it)) }
            Button(at.at, pickTime, Modifier.semantics { contentDescription = "${pages.routinesPage_time}: ${at.at}" })
            val days = listOf("" to pages.routinesPage_byWeek) + (1..MONTH_DAYS).map { "$it" to pages.routinesPage_dayOfMonth("$it") }
            Pick(pages.routinesPage_monthDay, days, at.monthDay?.toString().orEmpty()) { change(at.copy(monthDay = it.toIntOrNull())) }
        }
        "every" -> {
            val options = (INTERVALS + at.minutes).distinct().map { "$it" to pages.interval(it) }
            Pick(pages.routinesPage_interval, options, "${at.minutes}") { change(at.copy(minutes = it.toInt())) }
        }
        else -> Say(pages.routinesPage_callHint, size = LetterSizes.s13, color = colors.muted)
    }
}

/** What a watch looks at: its page and what matters there. News has no page: the task says what to look for. */
@Composable
private fun WatchPart(
    draft: Routine,
    change: (Routine) -> Unit,
) {
    val w = LocalWords.current
    val pages = pageWords()
    val watch = draft.watch ?: return
    val check = draft.check ?: return
    Named(pages.watches_kind)
    Segmented(
        pages.watches_kind,
        listOf("price" to pages.watches_kinds_price, "page" to pages.watches_kinds_page),
        watch.kind,
        { change(draft.copy(watch = watch.copy(kind = it, below = null))) },
    )
    Named(pages.watches_address)
    Field(
        check.of,
        { change(draft.copy(check = check.copy(of = it))) },
        pages.routinesPage_pagePlaceholder,
        Modifier.fillMaxWidth(),
        keyboard = KeyboardType.Uri,
    )
    Named(pages.watches_lookFor)
    Field(
        watch.lookFor.orEmpty(),
        { change(draft.copy(watch = watch.copy(lookFor = it.take(LOOK_FOR_MOST).ifEmpty { null }))) },
        "",
        Modifier.fillMaxWidth(),
    )
    if (watch.kind != "price") return
    // As typed: a number half written is no limit yet.
    var typed by rememberSaveable { mutableStateOf(watch.below?.let { typedAmount(it.cents, w.language) }.orEmpty()) }
    // The currency of who reads, for a limit that has none yet.
    val currency = watch.below?.currency ?: if (w.language.startsWith("pt")) "BRL" else "USD"
    Named(pages.watches_limit)
    Field(
        typed,
        { written ->
            typed = written
            val amount =
                written
                    .replace(',', '.')
                    .toBigDecimalOrNull()
                    ?.movePointRight(2)
                    ?.toLong()
            change(draft.copy(watch = watch.copy(below = amount?.takeIf { it > 0 }?.let { Price(it, currency) })))
        },
        "",
        Modifier.fillMaxWidth(),
        keyboard = KeyboardType.Decimal,
    )
}

@Composable
private fun Rules(
    activity: MainActivity,
    state: TeamState,
    draft: Routine,
    change: (Routine) -> Unit,
) {
    val w = LocalWords.current
    val pages = pageWords()
    val colors = LocalColors.current
    // A flow always tells how it ended, and a watch only what changed.
    if (draft.flowId == null && draft.watch == null) {
        Switch(pages.routinesPage_onlyNews, draft.onlyNews, pages.routinesPage_onlyNewsHelp) { change(draft.copy(onlyNews = it)) }
        if (state.workspace?.calls == true) {
            Switch(pages.routinesPage_ringMe, draft.ring, pages.routinesPage_ringMeHelp) { change(draft.copy(ring = it)) }
        }
    }
    if (draft.watch == null) CheckPart(activity, state, draft, change)
    Named(pages.routinesPage_until)
    val until = draft.until
    Pick(
        pages.routinesPage_until,
        listOf("forever" to pages.routinesPage_forever, "day" to pages.routinesPage_untilDay),
        if (until == null) "forever" else "day",
    ) { change(draft.copy(until = if (it == "day") LocalDate.now().plusDays(AHEAD_DAYS).toString() else null)) }
    if (until != null) {
        val day = runCatching { LocalDate.parse(until) }.getOrNull()
        val said = day?.let { w.shortDay(it) } ?: until
        Button(
            said,
            dayPicker(until) { change(draft.copy(until = it)) },
            Modifier.semantics {
                contentDescription = "${pages.routinesPage_lastRunDay}: $said"
            },
        )
        Say(pages.routinesPage_untilHelp, size = LetterSizes.s13, color = colors.muted)
    }
}

/** What is looked at by code before it runs. */
@Composable
private fun CheckPart(
    activity: MainActivity,
    state: TeamState,
    draft: Routine,
    change: (Routine) -> Unit,
) {
    val pages = pageWords()
    val check = draft.check
    val checks =
        listOf(
            "" to pages.routinesPage_noCheck,
            "item_done" to pages.routinesPage_checks_item_done,
            "conversation_ended" to pages.routinesPage_checks_conversation_ended,
            "file_exists" to pages.routinesPage_checks_file_exists,
            "file_changed" to pages.routinesPage_checks_file_changed,
            "page_answers" to pages.routinesPage_checks_page_answers,
            "page_changed" to pages.routinesPage_checks_page_changed,
        )
    Named(pages.routinesPage_check)
    Pick(pages.routinesPage_check, checks, check?.`when`.orEmpty()) { chosen ->
        // The same thing watched another way keeps what was said of it.
        val of = check?.takeIf { WATCHED[it.`when`] == WATCHED[chosen] }?.of.orEmpty()
        change(draft.copy(check = if (chosen.isEmpty()) null else Check(chosen, of)))
    }
    val watched = WATCHED[check?.`when`] ?: return
    val of = check?.of.orEmpty()

    fun watch(what: String) = change(draft.copy(check = check?.copy(of = what)))
    when (watched) {
        "task" -> {
            LaunchedEffect(Unit) { activity.graph.tell { read(PageQuestions.waiting("task")) } }
            val tasks = state.readAs("open:task", ListSerializer(Item.serializer())).orEmpty().map { it.id to it.title }
            // What is chosen and can no longer be listed stays chosen.
            val gone = listOfNotNull((of to pages.routinesPage_otherTask).takeIf { of.isNotEmpty() && tasks.none { it.first == of } })
            Pick(pages.routinesPage_chooseTask, gone + tasks, of, choose = ::watch)
        }
        "conversation" -> {
            val titles =
                state.workspace
                    ?.conversations
                    .orEmpty()
                    .map { it.title }
                    .distinct()
            val all = (titles + of).filter { it.isNotEmpty() }.distinct()
            Pick(pages.routinesPage_chooseConversation, all.map { it to it }, of, choose = ::watch)
        }
        else -> {
            val page = watched == "page"
            Field(
                of,
                ::watch,
                if (page) pages.routinesPage_pagePlaceholder else pages.routinesPage_filePlaceholder,
                Modifier.fillMaxWidth(),
                keyboard = if (page) KeyboardType.Uri else KeyboardType.Text,
            )
        }
    }
    val byChange = check?.`when`.orEmpty().endsWith("_changed")
    Say(pages.routinesPage_checkHelp(if (byChange) "true" else ""), size = LetterSizes.s13, color = LocalColors.current.muted)
}

/** The address of one called from outside, and its secret, shown once. */
@Composable
internal fun CallAddressPart(
    activity: MainActivity,
    address: JsonObject?,
    callable: Boolean,
    reachable: Boolean,
    advanced: Boolean,
    replace: () -> Unit,
) {
    val pages = pageWords()
    val colors = LocalColors.current
    if (address != null) {
        Secret(activity)
        val url = address["url"]?.jsonPrimitive?.content.orEmpty()
        val secret = address["secret"]?.jsonPrimitive?.content.orEmpty()
        Card {
            Say(pages.routinesPage_shownOnce, size = LetterSizes.s13, color = colors.inkOf("orange"), weight = FontWeight.Medium)
            listOfNotNull(
                pages.routinesPage_address to url,
                pages.routinesPage_secret to secret,
                // A command is of whoever has everything shown.
                (pages.routinesPage_example to "curl -X POST $url -H 'Authorization: Bearer $secret' -d 'hello'").takeIf { advanced },
            ).forEach { (label, text) ->
                Say(label, size = LetterSizes.s13, color = colors.muted)
                CodeBlock(text)
            }
        }
    } else if (callable) {
        Button(pages.routinesPage_newAddress, replace)
    } else {
        Say(pages.routinesPage_saveFirst, size = LetterSizes.s13, color = colors.muted)
    }
    if (!reachable) Say(pages.routinesPage_onlyHere, size = LetterSizes.s13, color = colors.inkOf("orange"))
}

/** The runs there were, the latest first; a quiet one left nothing to be opened. */
@Composable
internal fun RunList(
    runs: List<Run>,
    way: Way,
) {
    val pages = pageWords()
    val colors = LocalColors.current
    runs.forEach { run ->
        val status =
            when (run.status) {
                "queued" -> pages.routinesPage_status_queued
                "running" -> pages.routinesPage_status_running
                "waiting" -> pages.routinesPage_status_waiting
                "paused" -> pages.routinesPage_status_paused
                "failed" -> pages.routinesPage_status_failed
                "limit" -> pages.routinesPage_status_limit
                "stopped" -> pages.routinesPage_status_stopped
                else -> pages.routinesPage_status_done
            }
        val dot =
            when (run.status) {
                "running" -> colors.blue
                "waiting", "limit", "paused" -> colors.inkOf("orange")
                "done" -> colors.inkOf("green")
                "failed" -> colors.red
                else -> colors.outline
            }
        val took = run.tookMs?.takeIf { run.status == "done" }?.let { took(it) }
        val open = if (run.quiet) Modifier else Modifier.clickable(role = Role.Button) { way.go(Place.Chat(run.conversationId)) }
        Row(
            open.fillMaxWidth().heightIn(min = 44.dp),
            Arrangement.spacedBy(10.dp),
            Alignment.CenterVertically,
        ) {
            Box(Modifier.size(8.dp).background(dot, CircleShape))
            Say(momentSaid(run.at), Modifier.weight(1f), LetterSizes.s13)
            Say(if (run.quiet) pages.routinesPage_quiet else took ?: status, size = LetterSizes.s13, color = colors.muted)
        }
    }
}
