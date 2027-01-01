// The parts of the sentence of an automation (web/src/automations/WhenBlock.svelte,
// OnlyIfBlock.svelte, StepBlock.svelte and Block.svelte).
package anarchy.app.screens

import anarchy.app.MainActivity
import anarchy.app.ui.Button
import anarchy.app.ui.Card
import anarchy.app.ui.Choice
import anarchy.app.ui.Field
import anarchy.app.ui.IconButton
import anarchy.app.ui.Menu
import anarchy.app.ui.Pick
import anarchy.app.ui.Say
import anarchy.app.ui.timeOf
import anarchy.shared.contract.Automation
import anarchy.shared.contract.Condition
import anarchy.shared.contract.Listed
import anarchy.shared.contract.Missing
import anarchy.shared.contract.PathStep
import anarchy.shared.generated.Art
import anarchy.shared.generated.Icons
import anarchy.shared.generated.LetterSizes
import anarchy.shared.generated.PageWords
import anarchy.shared.look.BotFace
import anarchy.shared.look.Icon
import anarchy.shared.look.LocalColors
import anarchy.shared.look.LocalWords
import anarchy.shared.look.inkOf
import anarchy.shared.look.named
import anarchy.shared.look.pageWords
import anarchy.shared.state.TeamState
import anarchy.shared.things.EVENT_FIELDS
import anarchy.shared.things.MISSABLE
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import java.time.LocalDate
import java.time.ZoneId
import java.time.format.TextStyle

/** The words before an event and the event itself. */
internal fun eventWords(
    pages: PageWords,
    event: String,
): Pair<String, String> =
    when (event) {
        "mail_arrived" -> pages.automations_events_mail_arrived_lead to pages.automations_events_mail_arrived_word
        "file_arrived" -> pages.automations_events_file_arrived_lead to pages.automations_events_file_arrived_word
        "item_made" -> pages.automations_events_item_made_lead to pages.automations_events_item_made_word
        "item_done" -> pages.automations_events_item_done_lead to pages.automations_events_item_done_word
        "item_due" -> pages.automations_events_item_due_lead to pages.automations_events_item_due_word
        "item_late" -> pages.automations_events_item_late_lead to pages.automations_events_item_late_word
        "bot_done" -> pages.automations_events_bot_done_lead to pages.automations_events_bot_done_word
        "bot_failed" -> pages.automations_events_bot_failed_lead to pages.automations_events_bot_failed_word
        "bot_waits" -> pages.automations_events_bot_waits_lead to pages.automations_events_bot_waits_word
        "quiet" -> pages.automations_events_quiet_lead to pages.automations_events_quiet_word
        "event_soon" -> pages.automations_events_event_soon_lead to pages.automations_events_event_soon_word
        "event_changed" -> pages.automations_events_event_changed_lead to pages.automations_events_event_changed_word
        "call" -> pages.automations_events_call_lead to pages.automations_events_call_word
        "telegram" -> pages.automations_events_telegram_lead to pages.automations_events_telegram_word
        "page_changed" -> pages.automations_events_page_changed_lead to pages.automations_events_page_changed_word
        "price_under" -> pages.automations_events_price_under_lead to pages.automations_events_price_under_word
        "spent_over" -> pages.automations_events_spent_over_lead to pages.automations_events_spent_over_word
        "meeting_ended" -> pages.automations_events_meeting_ended_lead to pages.automations_events_meeting_ended_word
        "place" -> pages.automations_events_place_lead to pages.automations_events_place_word
        "notice_arrived" -> pages.automations_events_notice_arrived_lead to pages.automations_events_notice_arrived_word
        else -> "" to pages.automations_unknown(event)
    }

private class FieldWords(
    val lead: String,
    val name: String,
    val any: String,
)

private fun fieldWords(
    pages: PageWords,
    field: String,
): FieldWords =
    when (field) {
        "from" -> FieldWords(pages.automations_fields_from_lead, pages.automations_fields_from_name, pages.automations_fields_from_any)
        "subject" ->
            FieldWords(pages.automations_fields_subject_lead, pages.automations_fields_subject_name, pages.automations_fields_subject_any)
        "account" ->
            FieldWords(pages.automations_fields_account_lead, pages.automations_fields_account_name, pages.automations_fields_account_any)
        "type" -> FieldWords(pages.automations_fields_type_lead, pages.automations_fields_type_name, pages.automations_fields_type_any)
        "kind" -> FieldWords(pages.automations_fields_kind_lead, pages.automations_fields_kind_name, pages.automations_fields_kind_any)
        "list" -> FieldWords(pages.automations_fields_list_lead, pages.automations_fields_list_name, pages.automations_fields_list_any)
        "bot" -> FieldWords(pages.automations_fields_bot_lead, pages.automations_fields_bot_name, pages.automations_fields_bot_any)
        "calendar" ->
            FieldWords(
                pages.automations_fields_calendar_lead,
                pages.automations_fields_calendar_name,
                pages.automations_fields_calendar_any,
            )
        "after" -> FieldWords(pages.automations_fields_after_lead, pages.automations_fields_after_name, pages.automations_fields_after_any)
        "watch" -> FieldWords(pages.automations_fields_watch_lead, pages.automations_fields_watch_name, pages.automations_fields_watch_any)
        "under" -> FieldWords(pages.automations_fields_under_lead, pages.automations_fields_under_name, pages.automations_fields_under_any)
        "over" -> FieldWords(pages.automations_fields_over_lead, pages.automations_fields_over_name, pages.automations_fields_over_any)
        "place" -> FieldWords(pages.automations_fields_place_lead, pages.automations_fields_place_name, pages.automations_fields_place_any)
        "moved" -> FieldWords(pages.automations_fields_moved_lead, pages.automations_fields_moved_name, pages.automations_fields_moved_any)
        "app" -> FieldWords(pages.automations_fields_app_lead, pages.automations_fields_app_name, pages.automations_fields_app_any)
        "words" -> FieldWords(pages.automations_fields_words_lead, pages.automations_fields_words_name, pages.automations_fields_words_any)
        else -> FieldWords(pages.automations_fields_before_lead, pages.automations_fields_before_name, pages.automations_fields_before_any)
    }

/** The same, of what did not happen: only these can be waited for by a day. */
private fun missedWords(
    pages: PageWords,
    event: String,
): Pair<String, String> =
    when (event) {
        "mail_arrived" -> pages.automations_missed_mail_arrived_lead to pages.automations_missed_mail_arrived_word
        "file_arrived" -> pages.automations_missed_file_arrived_lead to pages.automations_missed_file_arrived_word
        "item_made" -> pages.automations_missed_item_made_lead to pages.automations_missed_item_made_word
        "item_done" -> pages.automations_missed_item_done_lead to pages.automations_missed_item_done_word
        "bot_done" -> pages.automations_missed_bot_done_lead to pages.automations_missed_bot_done_word
        "event_changed" -> pages.automations_missed_event_changed_lead to pages.automations_missed_event_changed_word
        "call" -> pages.automations_missed_call_lead to pages.automations_missed_call_word
        "telegram" -> pages.automations_missed_telegram_lead to pages.automations_missed_telegram_word
        "meeting_ended" -> pages.automations_missed_meeting_ended_lead to pages.automations_missed_meeting_ended_word
        "page_changed" -> pages.automations_missed_page_changed_lead to pages.automations_missed_page_changed_word
        "price_under" -> pages.automations_missed_price_under_lead to pages.automations_missed_price_under_word
        "place" -> pages.automations_missed_place_lead to pages.automations_missed_place_word
        else -> eventWords(pages, event)
    }

/** What draws each event where it is chosen. */
private val LOOKS: Map<String, Pair<Art, String>> =
    mapOf(
        "mail_arrived" to (Icons.mail to "blue"),
        "file_arrived" to (Icons.fileText to "violet"),
        "item_made" to (Icons.squarePen to "green"),
        "item_done" to (Icons.listChecks to "green"),
        "item_due" to (Icons.alarmClock to "yellow"),
        "item_late" to (Icons.clock to "pink"),
        "bot_done" to (Icons.messageCircle to "green"),
        "bot_failed" to (Icons.triangleAlert to "orange"),
        "bot_waits" to (Icons.hand to "yellow"),
        "quiet" to (Icons.messageCircle to "green"),
        "event_soon" to (Icons.calendarClock to "violet"),
        "event_changed" to (Icons.calendar to "violet"),
        "call" to (Icons.plug to "blue"),
        "telegram" to (Icons.send to "blue"),
        "page_changed" to (Icons.globe to "blue"),
        "price_under" to (Icons.shoppingBasket to "yellow"),
        "spent_over" to (Icons.wallet to "green"),
        "meeting_ended" to (Icons.messages to "violet"),
        "place" to (Icons.mapPin to "orange"),
        "notice_arrived" to (Icons.bell to "pink"),
    )

private val OWN_LOOK = setOf("page_changed", "price_under", "spent_over", "meeting_ended", "place", "notice_arrived")

/** The drawing of the block that says when: of the newer events, their own. */
private fun blockOf(event: String): Pair<Art, String> =
    when {
        event in OWN_LOOK -> LOOKS.getValue(event)
        event == "mail_arrived" -> Icons.mail to "orange"
        else -> Icons.zap to "orange"
    }

internal fun stateOf(
    pages: PageWords,
    state: String,
): String =
    when (state) {
        "pending" -> pages.automations_states_pending
        "running" -> pages.automations_states_running
        "waiting" -> pages.automations_states_waiting
        "failed" -> pages.automations_states_failed
        "stopped" -> pages.automations_states_stopped
        "skipped" -> pages.automations_states_skipped
        else -> pages.automations_states_done
    }

/** Why a run failed: only the reasons that have words of their own. */
@Composable
internal fun reasonOf(
    state: TeamState,
    draft: Automation,
    reason: String?,
): String {
    val w = LocalWords.current
    val bot =
        state.agent(
            draft.steps
                .firstOrNull()
                ?.agentId
                .orEmpty(),
        )
    val engine = mapOf("claude" to "Claude", "codex" to "Codex")[bot.engine].orEmpty()
    return when (reason) {
        "signedOut" -> w.pill_failure_signedOut(engine)
        "quotaExceeded" -> w.pill_failure_quotaExceeded()
        "overloaded" -> w.pill_failure_overloaded()
        "contextFull" -> w.pill_failure_contextFull()
        "serverStopped" -> w.pill_failure_serverStopped()
        "silent" -> w.pill_failure_silent()
        "unasked" -> w.pill_failure_unasked()
        else -> pageWords().automations_unknownReason
    }
}

/** One part of the sentence: its drawing, what it says and what may be done with it. */
@Composable
private fun Block(
    label: String,
    tone: String,
    drawing: @Composable () -> Unit,
    choices: List<Choice> = emptyList(),
    content: @Composable () -> Unit,
) {
    val pages = pageWords()
    var menu by rememberSaveable { mutableStateOf(false) }
    Card {
        Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(12.dp)) {
            drawing()
            Column(Modifier.weight(1f), Arrangement.spacedBy(8.dp)) {
                Say(label, size = LetterSizes.s14, color = LocalColors.current.inkOf(tone), weight = FontWeight.SemiBold)
                content()
            }
            if (choices.isNotEmpty()) {
                IconButton(Icons.ellipsis, pages.automations_more(label), { menu = true }, size = 44.dp)
            }
        }
    }
    if (menu) Menu(label, choices, { menu = false })
}

@Composable
private fun Drawn(
    art: Art,
    color: String,
) = Icon(art, LocalColors.current.named(color), size = 48.dp, lit = true)

@Composable
internal fun AutomationBlocks(
    activity: MainActivity,
    state: TeamState,
    draft: Automation,
    /** What of the person's it can listen to. */
    own: Listed<Automation>,
    change: (Automation) -> Unit,
) {
    val pages = pageWords()
    WhenBlock(state, draft, own, change)
    if (draft.onlyIf != null || "subject" in draft.filters) OnlyIfBlock(draft, change)
    if (draft.gather != null) GatherBlock(draft, change)
    draft.steps.indices.forEach { StepBlock(state, draft, it, change) }
    Block(pages.automations_before, "blue", { Drawn(Icons.hand, "blue") }) {
        Say(pages.automations_ask)
        val asks =
            listOf(
                "outside" to pages.automations_asks_outside,
                "always" to pages.automations_asks_always,
                "never" to pages.automations_asks_never,
            )
        Pick(pages.automations_ask, asks, draft.ask) { change(draft.copy(ask = it)) }
    }
    if (!state.participates) return
    Button(pages.automations_addStep, { change(draft.copy(steps = draft.steps + PathStep(agentId = ""))) }, Modifier.fillMaxWidth())
    if (draft.onlyIf == null && draft.missing == null) {
        Button(pages.automations_addCondition, { change(draft.copy(onlyIf = Condition("sentence"))) }, Modifier.fillMaxWidth())
    }
}

@Composable
private fun WhenBlock(
    state: TeamState,
    draft: Automation,
    own: Listed<Automation>,
    change: (Automation) -> Unit,
) {
    val pages = pageWords()
    val fields = EVENT_FIELDS[draft.event].orEmpty()
    // Shown in the sentence: the first of the event, and those that were given a value. The subject is said under "only if".
    val shown = fields.filterIndexed { at, field -> field != "subject" && (at == 0 || field in draft.filters) }
    val missing = draft.missing

    fun set(
        field: String,
        value: String?,
    ) = change(draft.copy(filters = if (value == null) draft.filters - field else draft.filters + (field to value)))

    val waiting =
        if (missing != null) {
            listOf(
                Choice(pages.automations_whenItHappens) { change(draft.copy(missing = null)) },
                if (missing.hour == null) {
                    Choice(pages.automations_addField(pages.automations_atHour_name)) {
                        change(draft.copy(missing = missing.copy(hour = DEFAULT_HOUR)))
                    }
                } else {
                    Choice(pages.automations_removeFilter(pages.automations_atHour_name)) {
                        change(draft.copy(missing = missing.copy(hour = null)))
                    }
                },
            )
        } else {
            listOfNotNull(
                // What did not happen is not gathered, and no bot can judge it.
                Choice(pages.automations_ifMissing) {
                    val condition = draft.onlyIf?.takeIf { it.kind != "sentence" }
                    change(draft.copy(missing = Missing("month", DEFAULT_DAY), gather = null, onlyIf = condition))
                }.takeIf { draft.event in MISSABLE },
                Choice(pages.automations_gather) { change(draft.copy(gather = "hour")) }.takeIf { draft.gather == null },
            )
        }
    val choices =
        fields.filter { it !in shown && it !in draft.filters }.map {
            Choice(pages.automations_addField(fieldWords(pages, it).name)) { set(it, "") }
        } +
            shown.drop(1).map { Choice(pages.automations_removeFilter(fieldWords(pages, it).name)) { set(it, null) } } +
            waiting
    val (art, color) = blockOf(draft.event)
    Block(pages.automations_when, "orange", { Drawn(art, color) }, choices) {
        val known = draft.event in EVENT_FIELDS
        val said: (String) -> Pair<String, String> = { if (missing != null) missedWords(pages, it) else eventWords(pages, it) }
        val (lead, word) = said(draft.event)
        if (lead.isNotEmpty()) Say(lead)
        if (known) {
            // The place waits to be offered: it is shown only where it was already chosen.
            val events =
                EVENT_FIELDS.keys
                    .filter { (missing == null || it in MISSABLE) && (it != "place" || draft.event == "place") }
                    .map { it to said(it).second }
            val colors = LocalColors.current
            Pick(
                pages.automations_event,
                events,
                draft.event,
                Modifier.testTag("automationEvent"),
                mark = { event -> LOOKS[event]?.let { Icon(it.first, colors.named(it.second), size = 24.dp, lit = true) } },
            ) { event ->
                change(draft.copy(event = event, filters = emptyMap(), missing = missing.takeIf { event in MISSABLE }))
            }
        } else {
            Say(word)
        }
        shown.forEach { field -> FieldPart(state, draft, own, field, field == shown.first()) { set(field, it) } }
        if (missing != null) Until(missing) { change(draft.copy(missing = it)) }
        if (draft.event == "call") Say(pages.automations_address, color = LocalColors.current.muted, size = LetterSizes.s13)
    }
}

private const val DEFAULT_DAY = 5
private const val DEFAULT_HOUR = 18
private const val MONTH_DAYS = 31
private const val WEEK_DAYS = 7
private const val DAY_HOURS = 24

/** By when it has not happened: a day of the month or of the week, and the hour where one was chosen. */
@Composable
private fun Until(
    missing: Missing,
    change: (Missing) -> Unit,
) {
    val w = LocalWords.current
    val pages = pageWords()
    val month = missing.every == "month"
    Say(if (month) pages.automations_until_month else pages.automations_until_week)
    val days =
        (1..MONTH_DAYS).map { "month:$it" to pages.automations_monthDay("$it") } +
            (1..WEEK_DAYS).map { "week:$it" to w.dayName(it, TextStyle.FULL).lowercase() }
    Pick(pages.automations_untilWhen, days, "${missing.every}:${missing.day}") {
        change(missing.copy(every = it.substringBefore(':'), day = it.substringAfter(':').toInt()))
    }
    val hour = missing.hour ?: return
    Say(pages.automations_atHour_lead)
    // As the phone writes hours, of 12 or of 24.
    val hours = (0 until DAY_HOURS).map { it.toString() to timeOf(atHour(it)) }
    Pick(pages.automations_atHour_name, hours, hour.toString()) { change(missing.copy(hour = it.toInt())) }
}

private fun atHour(hour: Int): Long =
    LocalDate
        .now()
        .atTime(hour, 0)
        .atZone(ZoneId.systemDefault())
        .toInstant()
        .toEpochMilli()

/** A field of the event: chosen from what there is, or written. */
@Composable
private fun FieldPart(
    state: TeamState,
    draft: Automation,
    own: Listed<Automation>,
    field: String,
    first: Boolean,
    set: (String?) -> Unit,
) {
    val pages = pageWords()
    val words = fieldWords(pages, field)
    val value = draft.filters[field].orEmpty()
    if (words.lead.isNotEmpty()) Say(words.lead)
    val list =
        when (field) {
            "type" ->
                listOf(
                    "image" to pages.automations_fileTypes_image,
                    "text" to pages.automations_fileTypes_text,
                    "other" to pages.automations_fileTypes_other,
                )
            "kind" ->
                listOf(
                    "task" to pages.automations_kinds_task,
                    "reminder" to pages.automations_kinds_reminder,
                    "entry" to pages.automations_kinds_entry,
                    "bill" to pages.automations_kinds_bill,
                    "expense" to pages.automations_kinds_expense,
                    "appointment" to pages.automations_kinds_appointment,
                    "document" to pages.automations_kinds_document,
                    "parcel" to pages.automations_kinds_parcel,
                    "medicine" to pages.automations_kinds_medicine,
                )
            "bot" -> state.bots.map { it.id to it.name }
            "watch" -> {
                val watched = if (draft.event == "price_under") "price" else "page"
                own.watches.filter { it.kind == watched }.map { it.id to it.name }
            }
            "place" -> own.places.map { it.name to it.name }
            "moved" -> listOf("arrived" to pages.automations_moved_arrived, "left" to pages.automations_moved_left)
            else -> null
        }
    if (list != null) {
        // The value it has is always among the choices.
        val kept = listOfNotNull((value to value).takeIf { value.isNotEmpty() && list.none { it.first == value } })
        Pick(words.name, listOf("" to words.any) + list + kept, value) { set(it.ifEmpty { null }) }
        return
    }
    val counted = field == "after" || field == "before"
    val keyboard =
        when {
            counted -> KeyboardType.Number
            field == "under" || field == "over" -> KeyboardType.Decimal
            else -> KeyboardType.Text
        }
    Field(
        value,
        { set(it.ifEmpty { if (first) null else "" }) },
        words.any.ifEmpty { words.name },
        Modifier.fillMaxWidth(),
        keyboard = keyboard,
    )
    val inHours = field == "after" && draft.event != "bot_waits" && draft.event != "quiet"
    if (counted) Say(if (inHours) pages.automations_hours else pages.automations_minutes)
}

@Composable
private fun GatherBlock(
    draft: Automation,
    change: (Automation) -> Unit,
) {
    val pages = pageWords()
    val choices = listOf(Choice(pages.automations_noGather) { change(draft.copy(gather = null)) })
    Block(pages.automations_gathered, "yellow", { Drawn(Icons.inbox, "yellow") }, choices) {
        Say(pages.automations_gatherWait)
        val waits =
            listOf(
                "tenMinutes" to pages.automations_gathers_tenMinutes,
                "hour" to pages.automations_gathers_hour,
                "day" to pages.automations_gathers_day,
            )
        Pick(pages.automations_gatherWait, waits, draft.gather ?: "hour") { change(draft.copy(gather = it)) }
        Say(pages.automations_once)
    }
}

@Composable
private fun OnlyIfBlock(
    draft: Automation,
    change: (Automation) -> Unit,
) {
    val pages = pageWords()
    val subject = draft.filters["subject"]
    val condition = draft.onlyIf
    val choices =
        listOfNotNull(
            subject?.let {
                Choice(pages.automations_removeFilter(pages.automations_fields_subject_name)) {
                    change(draft.copy(filters = draft.filters - "subject"))
                }
            },
            condition?.let { Choice(pages.automations_removeCondition) { change(draft.copy(onlyIf = null)) } },
        )
    Block(pages.automations_onlyIf, "violet", { Drawn(Icons.funnel, "violet") }, choices) {
        if (subject != null) {
            Say(pages.automations_fields_subject_lead)
            Field(
                subject,
                { change(draft.copy(filters = draft.filters + ("subject" to it))) },
                pages.automations_fields_subject_any,
                Modifier.fillMaxWidth(),
            )
        }
        if (condition == null) return@Block

        fun set(how: Condition) = change(draft.copy(onlyIf = how))
        if (condition.kind == "sentence") {
            Say(pages.automations_trueThat)
            Field(condition.text, { set(condition.copy(text = it)) }, pages.automations_conditionHint, Modifier.fillMaxWidth())
        } else {
            Field(condition.field, { set(condition.copy(field = it)) }, pages.automations_field, Modifier.fillMaxWidth())
            val ops =
                listOf(
                    "is" to pages.automations_compare_is,
                    "has" to pages.automations_compare_has,
                    "over" to pages.automations_compare_over,
                    "under" to pages.automations_compare_under,
                )
            Pick(pages.automations_condition, ops, condition.op) { set(condition.copy(op = it)) }
            Field(condition.value, { set(condition.copy(value = it)) }, pages.automations_value, Modifier.fillMaxWidth())
        }
    }
}

@Composable
private fun StepBlock(
    state: TeamState,
    draft: Automation,
    at: Int,
    change: (Automation) -> Unit,
) {
    val pages = pageWords()
    val step = draft.steps[at]

    fun set(how: PathStep) = change(draft.copy(steps = draft.steps.toMutableList().also { it[at] = how }))
    val choices =
        listOfNotNull(
            Choice(if (step.wait) pages.automations_noWait else pages.automations_wait) { set(step.copy(wait = !step.wait)) },
            Choice(pages.automations_moveUp) {
                change(draft.copy(steps = draft.steps.toMutableList().also { it.add(at - 1, it.removeAt(at)) }))
            }.takeIf { at > 0 },
            Choice(pages.automations_removeStep) { change(draft.copy(steps = draft.steps.filterIndexed { i, _ -> i != at })) }
                .takeIf { draft.steps.size > 1 },
        )
    val bot = step.agentId?.let { state.agent(it) }
    val face =
        @Composable {
            if (bot == null) Drawn(Icons.hand, "green") else BotFace(bot.shape, LocalColors.current.named(bot.color), size = 48.dp)
        }
    Block(pages.automations_then, "green", face, choices) {
        BotPick(state, pages.automations_bot, step.agentId.orEmpty()) { set(step.copy(agentId = it)) }
        Field(step.task, { set(step.copy(task = it)) }, pages.automations_taskHint, Modifier.fillMaxWidth().testTag("stepTask"), lines = 2)
        if (step.wait) Say(pages.automations_afterAsking, size = LetterSizes.s13, color = LocalColors.current.muted)
    }
}

/** A run of the latest ones, with why it failed and the way to its conversation. */
@Composable
internal fun RunLine(
    said: String,
    why: String?,
    open: (() -> Unit)?,
) {
    val pages = pageWords()
    Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(10.dp), Alignment.CenterVertically) {
        Column(Modifier.weight(1f)) {
            Say(said)
            why?.let { Say(it, size = LetterSizes.s13, color = LocalColors.current.muted) }
        }
        open?.let { Button(pages.automations_open, it, height = 44.dp) }
    }
}
