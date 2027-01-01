// The agenda on a phone: the days of a week, what the bots ask to mark and what is marked (web/src/agenda).
package anarchy.app.screens

import anarchy.app.MainActivity
import anarchy.app.graph
import anarchy.app.ui.Button
import anarchy.app.ui.Card
import anarchy.app.ui.Confirm
import anarchy.app.ui.IconButton
import anarchy.app.ui.Look
import anarchy.app.ui.Say
import anarchy.app.ui.Switch
import anarchy.app.ui.WaitingBot
import anarchy.app.ui.shortDay
import anarchy.app.ui.timeOf
import anarchy.app.ui.weekday
import anarchy.shared.contract.Agenda
import anarchy.shared.contract.Calendar
import anarchy.shared.contract.CalendarEvent
import anarchy.shared.contract.Commands
import anarchy.shared.contract.Item
import anarchy.shared.contract.Request
import anarchy.shared.generated.Icons
import anarchy.shared.generated.LetterSizes
import anarchy.shared.generated.Words
import anarchy.shared.look.LocalColors
import anarchy.shared.look.LocalWords
import anarchy.shared.look.named
import anarchy.shared.state.Questions
import anarchy.shared.state.TeamState
import anarchy.shared.state.after
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import kotlinx.serialization.builtins.ListSerializer
import java.time.DayOfWeek
import java.time.Instant
import java.time.LocalDate
import java.time.LocalDateTime
import java.time.ZoneId
import java.time.format.TextStyle
import java.time.temporal.TemporalAdjusters
import java.util.Locale

/** Each calendar has one, in the order they were linked. Violet is of the things kept here. */
private val TONES = listOf("blue", "orange", "green", "pink", "yellow")
private const val OURS_TONE = "violet"

/** The things kept here, among the calendars a device may hide. */
private const val OURS = "ours"

private const val WEEK = 7L
private const val HOUR_MS = 3_600_000L

/** What a bot asks to do with an event, out of what the server shows the person of it. */
private val PROPOSED = Regex("""(\d{4}-\d\d-\d\d)(?: (\d\d:\d\d))? to (\d{4}-\d\d-\d\d)(?: (\d\d:\d\d))?""")

/** One thing on the week: an event of a calendar, or a thing of ours with a date. */
class Entry(
    val id: String,
    val title: String,
    val tone: String,
    val startAt: Long,
    val endAt: Long,
    /** The first and last day, `YYYY-MM-DD`. */
    val day: String,
    val until: String,
    val allDay: Boolean,
    val event: CalendarEvent? = null,
    val item: Item? = null,
)

internal fun dayOf(at: Long): LocalDate = Instant.ofEpochMilli(at).atZone(ZoneId.systemDefault()).toLocalDate()

private fun midnight(day: String): Long =
    runCatching {
        LocalDate
            .parse(day)
            .atStartOfDay(ZoneId.systemDefault())
            .toInstant()
            .toEpochMilli()
    }.getOrDefault(0)

/** What the server answered, leaving out what the person hid, the earliest first (agenda/week.ts). */
private fun entriesOf(
    agenda: Agenda,
    calendars: List<Calendar>,
    unshown: Set<String>,
): List<Entry> {
    val events =
        agenda.events.filter { it.calendarId !in unshown }.map { event ->
            val index = calendars.indexOfFirst { it.id == event.calendarId }.coerceAtLeast(0)
            val first = event.day ?: dayOf(event.startAt).toString()
            Entry(
                event.id,
                event.title,
                TONES[index % TONES.size],
                event.startAt.takeIf { event.day == null } ?: midnight(first),
                event.endAt,
                first,
                event.until ?: first,
                event.day != null,
                event = event,
            )
        }
    val ours =
        agenda.items.takeIf { OURS !in unshown }.orEmpty().mapNotNull { item ->
            val day = item.day ?: return@mapNotNull null
            val start = item.dueAt ?: midnight(day)
            Entry("item-${item.id}", item.title, OURS_TONE, start, start + HOUR_MS, day, day, item.dueAt == null, item = item)
        }
    return (events + ours).sortedWith(compareBy<Entry> { it.startAt }.thenBy { it.title })
}

/** "Hoje", "Amanhã" or "Quinta, 24". */
fun Words.dayHeading(day: LocalDate): String =
    when (day) {
        LocalDate.now() -> agendaPage_today
        LocalDate.now().plusDays(1) -> agendaPage_tomorrow
        else -> "${weekday(day)}, ${day.dayOfMonth}"
    }

@Composable
fun AgendaScreen(
    activity: MainActivity,
    state: TeamState,
    way: Way,
) {
    val w = LocalWords.current
    val linked = state.workspace?.calendarOf?.contains(state.me) == true
    var linking by rememberSaveable { mutableStateOf(false) }
    val calendarRev = state.workspace?.calendarRev
    LaunchedEffect(calendarRev, linked) { if (linked) activity.graph.tell { read(Questions.calendars) } }
    val calendars =
        remember(state.read["calendars"]) { state.readAs("calendars", ListSerializer(Calendar.serializer())).orEmpty() }
    var offering by rememberSaveable { mutableStateOf(false) }
    if (offering) {
        LinkedOffers(activity, state, mail = false) { offering = false }
    } else if (linking || !linked) {
        val help = w.linking_calendarHelp
        val askForHelp = { askHelper(state, way, "", help) }
        CalendarLink(activity, state, calendars, { if (linked) linking = false else way.back() }, askForHelp) {
            linking = false
            // With no bot there is nobody to offer anything.
            offering = state.participates && state.bots.isNotEmpty()
        }
    } else {
        Week(activity, state, way, calendars) { linking = true }
    }
}

@Composable
private fun Week(
    activity: MainActivity,
    state: TeamState,
    way: Way,
    calendars: List<Calendar>,
    link: () -> Unit,
) {
    val w = LocalWords.current
    val colors = LocalColors.current
    val choices = activity.graph.choices
    val participates = !state.watches
    var weeks by rememberSaveable { mutableIntStateOf(0) }
    var from by rememberSaveable { mutableStateOf<String?>(null) }
    val monday = LocalDate.now().with(TemporalAdjusters.previousOrSame(DayOfWeek.MONDAY)).plusWeeks(weeks.toLong())
    val days = (0 until WEEK).map(monday::plusDays)
    val listed =
        days.find { it.toString() == from } ?: if (weeks == 0) LocalDate.now() else monday
    val first = days.first().toString()
    val question = Questions.days(first, days.last().toString())
    LaunchedEffect(state.workspace?.calendarRev, state.workspace?.itemsRev, first) {
        activity.graph.tell { read(question) }
    }
    val agenda =
        remember(state.read[question.name], state.writes) {
            (state.readAs(question.name, Agenda.serializer()) ?: Agenda()).after(state.writes, state.bots)
        }
    val entries = entriesOf(agenda, calendars, choices.unshown)
    val proposals =
        state.workspace?.requests.orEmpty().filter {
            it.approval.target == "calendar_put" && it.approval.answer == null
        }

    var chosen by rememberSaveable { mutableStateOf<String?>(null) }
    // Empty for something new.
    var writing by rememberSaveable { mutableStateOf<String?>(null) }
    var removing by rememberSaveable { mutableStateOf<String?>(null) }

    val add =
        @Composable {
            if (participates) {
                IconButton(
                    Icons.plus,
                    w.agendaPage_add,
                    { writing = "" },
                    Modifier.testTag("addEvent"),
                    size = 44.dp,
                    fill = colors.strong,
                    ink = colors.onStrong,
                )
            }
        }
    Section(w.apps["agenda"].orEmpty(), way, state, add) {
        Listing(activity, state, "agenda", 14) {
            item { Days(days, listed) { from = it.toString() } }
            items(proposals, key = { it.approval.id }) { Proposal(activity, state, it) }
            val groups =
                days
                    .filter { it >= listed }
                    .map { day -> day to entries.filter { it.day <= day.toString() && it.until >= day.toString() } }
                    .filter { it.second.isNotEmpty() }
            if (groups.isEmpty()) item { Say(w.agendaPage_nothing, color = colors.muted) }
            items(groups, key = { it.first.toString() }) { (day, held) ->
                Column(Modifier.fillMaxWidth(), Arrangement.spacedBy(8.dp)) {
                    Say(w.dayHeading(day), size = LetterSizes.s13, color = colors.muted, weight = FontWeight.Medium)
                    held.forEach { entry -> EntryRow(entry) { chosen = entry.id } }
                }
            }
            item {
                // With large letters each goes to a line of its own.
                FlowRow(Modifier.fillMaxWidth(), Arrangement.SpaceBetween) {
                    fun turn(by: Int) {
                        weeks += by
                        from = null
                    }
                    Button(w.agendaPage_previousWeek, { turn(-1) }, look = Look.Quiet, height = 44.dp)
                    Button(w.agendaPage_nextWeek, { turn(1) }, look = Look.Quiet, height = 44.dp)
                }
            }
            item {
                Card(radius = 24.dp) {
                    Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                        Say(w.agendaPage_calendars, Modifier.weight(1f), LetterSizes.s16, weight = FontWeight.SemiBold)
                        if (participates) Button(w.agendaPage_linkAnother, link, look = Look.Quiet, height = 44.dp)
                    }
                    val rows =
                        calendars.mapIndexed { index, one -> Triple(one.id, one.name, TONES[index % TONES.size]) } +
                            Triple(OURS, w.agendaPage_ours, OURS_TONE)
                    rows.forEach { (id, name, tone) ->
                        val dot = @Composable { Box(Modifier.size(10.dp).background(colors.named(tone), CircleShape)) }
                        Switch(name, id !in choices.unshown, lead = dot) { choices.show(id, it) }
                        calendars.find { it.id == id }?.error?.let {
                            Say(w.linking_errors[it] ?: it, size = LetterSizes.s13, color = colors.orangeInk)
                        }
                    }
                }
            }
        }
    }

    fun canChange(entry: Entry) = participates && (entry.item != null || entry.event?.editable == true)
    entries.find { it.id == chosen }?.let { entry ->
        EntrySheet(
            entry,
            change = { writing = entry.id }.takeIf { canChange(entry) },
            takeOut = { removing = entry.id }.takeIf { canChange(entry) },
        ) { chosen = null }
    }
    val open = entries.find { it.id == writing }
    if (participates && (writing == "" || open != null)) {
        EventSheet(activity, calendars, open, listed.toString()) { writing = null }
    }
    entries.find { it.id == removing }?.let { entry ->
        Confirm(
            Icons.trash,
            w.agendaPage_removeTitle(entry.title),
            w.agendaPage_removeText,
            w.agendaPage_removeConfirm,
            {
                val command =
                    entry.item?.let { Commands.removeItem(it.id) }
                        ?: Commands.takeOut(entry.event!!.id)
                activity.graph.tell { write(command) }
                chosen = null
            },
            { removing = null },
        )
    }
}

/** The seven days of the week, to begin the list at one of them. */
@Composable
private fun Days(
    days: List<LocalDate>,
    listed: LocalDate,
    choose: (LocalDate) -> Unit,
) {
    val w = LocalWords.current
    val colors = LocalColors.current
    Row(Modifier.fillMaxWidth().semantics { contentDescription = w.agendaPage_days }, Arrangement.spacedBy(4.dp)) {
        days.forEach { day ->
            val on = day == listed
            val heard = "${w.weekday(day)}, ${day.dayOfMonth}"
            Column(
                Modifier
                    .weight(1f)
                    .heightIn(min = 60.dp)
                    .clip(RoundedCornerShape(18.dp))
                    .background(if (on) colors.strong else colors.window)
                    .selectable(on, role = Role.Tab) { choose(day) }
                    .semantics { contentDescription = heard },
                Arrangement.Center,
                Alignment.CenterHorizontally,
            ) {
                val narrow = day.dayOfWeek.getDisplayName(TextStyle.NARROW, Locale.forLanguageTag(w.language)).uppercase()
                Say(narrow, size = LetterSizes.s12, color = if (on) colors.onStrong else colors.muted)
                Say(
                    day.dayOfMonth.toString(),
                    size = LetterSizes.s16,
                    color = if (on) colors.onStrong else colors.ink,
                    weight = FontWeight.SemiBold,
                )
            }
        }
    }
}

/** A bot asks to mark, change or remove something: only yes or no. */
@Composable
private fun Proposal(
    activity: MainActivity,
    state: TeamState,
    request: Request,
) {
    val w = LocalWords.current
    val colors = LocalColors.current
    val parts =
        request.approval.command
            .orEmpty()
            .split('\n')
    val (what, title, time) = List(3) { parts.getOrElse(it) { "" } }
    val times = PROPOSED.matchEntire(time)?.groupValues ?: return
    val kind =
        when {
            what.startsWith("Add") -> "add"
            what.startsWith("Remove") -> "remove"
            else -> "change"
        }
    val asked =
        mapOf("add" to w.agendaPage_mayAdd, "change" to w.agendaPage_mayChange, "remove" to w.agendaPage_mayRemove)
            .getValue(kind)
    val day = LocalDate.parse(times[1])
    val name = w.weekday(day).lowercase()
    val at =
        times[2].takeIf { it.isNotEmpty() }?.let {
            val start = LocalDateTime.parse("${times[1]}T$it").atZone(ZoneId.systemDefault())
            w.agendaPage_at(name, timeOf(start.toInstant().toEpochMilli()))
        }
    val agent = state.agent(request.agentId)
    Card(edge = colors.orange) {
        WaitingBot(agent) {
            Say(asked, size = LetterSizes.s16, weight = FontWeight.SemiBold)
            Say("$title, ${at ?: name}", size = LetterSizes.s13, color = colors.orangeInk, weight = FontWeight.Medium)
        }
        if (!state.watches) {
            val yes = w.agendaPage_yes[kind].orEmpty()
            Answers(activity, state, request.conversationId, request.approval, null, yes to w.agendaPage_no)
        }
    }
}

@Composable
private fun EntryRow(
    entry: Entry,
    open: () -> Unit,
) {
    val w = LocalWords.current
    val colors = LocalColors.current
    val shape = RoundedCornerShape(20.dp)
    val detail =
        when {
            entry.item != null -> if (entry.item.kind == "task") w.agendaPage_task else w.agendaPage_reminder
            !entry.event?.place.isNullOrEmpty() -> entry.event.place.orEmpty()
            entry.allDay -> w.agendaPage_allDay
            else -> w.agendaPage_until(timeOf(entry.endAt))
        }
    Card(Modifier.clip(shape).clickable(role = Role.Button, onClick = open), radius = 20.dp, padding = 14.dp) {
        Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(14.dp), Alignment.CenterVertically) {
            // As wide as the letters ask, the same on every line.
            val hour = Modifier.width(44.dp * LocalDensity.current.fontScale)
            Say(if (entry.allDay) "" else timeOf(entry.startAt), hour, weight = FontWeight.SemiBold)
            Box(Modifier.size(width = 4.dp, height = 36.dp).background(colors.named(entry.tone), CircleShape))
            Column(Modifier.weight(1f)) {
                Say(entry.title, weight = FontWeight.SemiBold, lines = 1)
                Say(detail, size = LetterSizes.s13, color = colors.muted, lines = 1)
            }
        }
    }
}

/** When an entry is, as its sheet says it: "Quinta, 14:00 às 15:00". */
@Composable
fun whenIs(entry: Entry): String {
    val w = LocalWords.current
    val date = LocalDate.parse(entry.day)
    val ahead = date.toEpochDay() - LocalDate.now().toEpochDay()
    val day =
        when {
            ahead == 0L -> w.agendaPage_today
            ahead == 1L -> w.agendaPage_tomorrow
            ahead in -(WEEK - 1)..<WEEK -> w.weekday(date)
            else -> w.shortDay(date)
        }
    val hours = if (entry.allDay) w.agendaPage_allDay else w.agendaPage_between(timeOf(entry.startAt), timeOf(entry.endAt))
    return "$day, $hours"
}
