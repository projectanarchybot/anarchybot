// Health on a phone (web/src/things/HealthPage.svelte): the doses of today, the next visit, a measure
// over the week and how the person felt. None of it stays in screenshots.
package anarchy.app.screens

import anarchy.app.MainActivity
import anarchy.app.graph
import anarchy.app.ui.Button
import anarchy.app.ui.Card
import anarchy.app.ui.Say
import anarchy.app.ui.Sheet
import anarchy.app.ui.timeOf
import anarchy.shared.contract.Commands
import anarchy.shared.contract.Item
import anarchy.shared.generated.Icons
import anarchy.shared.generated.LetterSizes
import anarchy.shared.glance.locale
import anarchy.shared.look.Icon
import anarchy.shared.look.LocalColors
import anarchy.shared.look.LocalWords
import anarchy.shared.look.inkOf
import anarchy.shared.look.pageWords
import anarchy.shared.look.soft
import anarchy.shared.state.PageQuestions
import anarchy.shared.state.TeamState
import anarchy.shared.things.Week
import anarchy.shared.things.clockTime
import anarchy.shared.things.dateOrNull
import anarchy.shared.things.dayLabel
import anarchy.shared.things.doses
import anarchy.shared.things.field
import anarchy.shared.things.takenOn
import anarchy.shared.things.value
import anarchy.shared.things.weekOf
import anarchy.shared.things.written
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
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
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import java.time.Instant
import java.time.LocalDate
import java.time.ZoneId
import java.time.format.TextStyle

private val HEALTH_KINDS = listOf("medicine", "appointment", "health")
private const val FELT_SHOWN = 4

/** The most a day of the week is raised above the lowest one. */
private const val CHART_RISE = 60
private const val CHART_FLOOR = 20
private const val MORNING_END = 12

private fun dayAt(at: Long): LocalDate = Instant.ofEpochMilli(at).atZone(ZoneId.systemDefault()).toLocalDate()

@Composable
fun HealthScreen(
    activity: MainActivity,
    state: TeamState,
    way: Way,
) {
    Secret(activity)
    val w = LocalWords.current
    val pages = pageWords()
    val colors = LocalColors.current
    val medicines = PageQuestions.things("medicine")
    val appointments = PageQuestions.waiting("appointment")
    val health = PageQuestions.things("health")
    LaunchedEffect(state.workspace?.itemsRev) {
        activity.graph.tell {
            read(medicines)
            read(appointments)
            read(health)
        }
    }
    val today = LocalDate.now()
    val taken =
        remember(state.read[medicines.name], state.writes) {
            state.things(medicines.name).filter { it.kind == "medicine" }
        }
    val next =
        remember(state.read[appointments.name], state.writes) {
            state.things(appointments.name).firstOrNull {
                it.kind == "appointment" &&
                    it.doneAt == null &&
                    dateOrNull(it.day)?.isBefore(today) == false
            }
        }
    val noted =
        remember(state.read[health.name], state.writes) {
            state.things(health.name).filter { it.kind == "health" }
        }
    val doses =
        taken.filter { medicine ->
            medicine.takenOn(today) && medicine.doses(today).isNotEmpty() && medicine.doneAt?.let { dayAt(it) == today } != false
        }
    val week = weekOf(noted, today)
    val felt = noted.filter { it.value == null }.sortedByDescending { it.day.orEmpty() }.take(FELT_SHOWN)
    val answered = listOf(medicines, appointments, health).all { state.read[it.name] != null }
    val nothing = answered && taken.isEmpty() && next == null && noted.isEmpty()
    var writing by rememberSaveable(stateSaver = wired(Writing.serializer())) { mutableStateOf<Writing?>(null) }
    var readings by rememberSaveable { mutableStateOf(false) }

    fun add(
        kind: String = "medicine",
        start: Begun = Begun(),
    ) {
        writing = Writing(listOf(kind) + (HEALTH_KINDS - kind), start = start)
    }

    fun change(item: Item) {
        if (state.participates) writing = Writing(listOf(item.kind), item)
    }

    fun dayOf(item: Item): String = dateOrNull(item.day)?.let { dayLabel(w, pages, it, today) }.orEmpty()

    fun lastWhen(of: Week): String {
        val said = dayOf(of.last).lowercase(w.locale)
        val early = of.last.dueAt?.let { Instant.ofEpochMilli(it).atZone(ZoneId.systemDefault()).hour < MORNING_END } == true
        return if (early) "$said ${pages.things_early}" else said
    }

    val actions =
        @Composable {
            if (state.participates) AddButton(pages.things_note, "addHealth") { add() }
        }
    PageList(activity, state, way, "saude", "health", actions, 12) {
        if (nothing && state.participates) {
            item {
                val names = pages.things_healthExamples_name
                Column(Modifier.fillMaxWidth(), Arrangement.spacedBy(8.dp)) {
                    Heading(pages.things_examplesTitle)
                    Examples(state, names.zip(pages.things_healthExamples_detail)) { name ->
                        val kind = pages.things_healthExamples_kind[names.indexOf(name)]
                        add(kind, Begun(if (kind == "health") "" else name))
                    }
                }
            }
        }
        if (doses.isNotEmpty()) {
            item {
                Column(Modifier.fillMaxWidth(), Arrangement.spacedBy(8.dp)) {
                    Heading(pages.things_todayMedicines)
                    Card {
                        doses.forEach { medicine ->
                            FlowRow(
                                Modifier.fillMaxWidth(),
                                Arrangement.spacedBy(10.dp),
                                itemVerticalAlignment = Alignment.CenterVertically,
                            ) {
                                Column(Modifier.weight(1f).heightIn(min = 44.dp).clickable(role = Role.Button) { change(medicine) }) {
                                    Say(medicine.title, weight = FontWeight.SemiBold, lines = 2)
                                    Say(medicine.field("dose"), size = LetterSizes.s13, color = colors.muted, lines = 2)
                                }
                                medicine.doses(today).forEach { dose ->
                                    Chip(
                                        dose.time,
                                        dose.taken,
                                        pages.things_doseNamed(medicine.title, clockTime(dose.time)),
                                        state.participates,
                                    ) {
                                        activity.graph.tell { write(Commands.finishItem(medicine.id, it, dose.time)) }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        next?.let { visit ->
            item {
                Column(Modifier.fillMaxWidth(), Arrangement.spacedBy(8.dp)) {
                    Heading(pages.things_nextVisit)
                    Card(Modifier.clickable(role = Role.Button) { change(visit) }) {
                        val at = visit.dueAt?.let { ", ${timeOf(it)}" }.orEmpty()
                        Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(12.dp), Alignment.CenterVertically) {
                            Tile(Icons.calendar, "red")
                            Column(Modifier.weight(1f)) {
                                Say(visit.title, size = LetterSizes.s16, weight = FontWeight.Medium, lines = 2)
                                Say(
                                    listOf(dayOf(visit) + at, visit.field("bring")).filter { it.isNotEmpty() }.joinToString(". "),
                                    size = LetterSizes.s13,
                                    color = colors.muted,
                                    lines = 3,
                                )
                            }
                        }
                    }
                }
            }
        }
        week?.let { of ->
            item {
                Column(Modifier.fillMaxWidth(), Arrangement.spacedBy(8.dp)) {
                    Heading(pages.things_measureName(of.measure))
                    Card(Modifier.clickable(role = Role.Button) { readings = true }) {
                        Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                            Column(Modifier.weight(1f)) {
                                Say(of.last.title, size = LetterSizes.s16, weight = FontWeight.Medium)
                                Say(
                                    pages.things_lastAndRange(lastWhen(of), written(of.lowest), written(of.highest)),
                                    size = LetterSizes.s13,
                                    color = colors.muted,
                                )
                            }
                            Icon(Icons.chevronRight, colors.muted, size = 20.dp)
                        }
                    }
                }
            }
        }
        if (felt.isNotEmpty()) {
            item {
                Column(Modifier.fillMaxWidth(), Arrangement.spacedBy(8.dp)) {
                    Heading(pages.things_felt)
                    Card {
                        felt.forEach { one ->
                            Column(Modifier.fillMaxWidth().heightIn(min = 52.dp).clickable(role = Role.Button) { change(one) }) {
                                Say(one.title, size = LetterSizes.s16, lines = 2)
                                Say(dayOf(one), size = LetterSizes.s13, color = colors.muted)
                            }
                        }
                    }
                }
            }
        }
        item {
            Column(Modifier.fillMaxWidth(), Arrangement.spacedBy(12.dp)) {
                if (state.participates && !nothing) {
                    Button(pages.things_prepareForDoctor, { askHelper(state, way, pages.things_doctorRequest) }, Modifier.fillMaxWidth())
                }
                Say(pages.things_notDiagnosis, size = LetterSizes.s13, color = colors.muted)
            }
        }
    }
    writing?.let { form -> ThingForm(activity, state, form.kinds, form.item, { writing = null }, form.start) }
    val shown = week
    if (readings && shown != null) {
        Sheet(pages.things_lastDays(shown.measure), { readings = false }) {
            Say(
                pages.things_between(
                    written(shown.lowest),
                    written(shown.highest),
                    shown.measure.contains("press", ignoreCase = true),
                    shown.last.title,
                    lastWhen(shown),
                ),
                color = colors.muted,
            )
            Chart(shown, today) {
                readings = false
                change(it)
            }
        }
    }
}

/** One time of a medicine: green and checked once taken. */
@Composable
private fun Chip(
    time: String,
    taken: Boolean,
    label: String,
    enabled: Boolean,
    take: (Boolean) -> Unit,
) {
    val colors = LocalColors.current
    Row(
        Modifier
            .heightIn(min = 48.dp)
            .clip(CircleShape)
            .background(if (taken) colors.soft("green") else Color.Transparent)
            .border(1.dp, if (taken) Color.Transparent else colors.outline, CircleShape)
            .toggleable(taken, enabled = enabled, role = Role.Checkbox, onValueChange = take)
            .semantics { contentDescription = label }
            .padding(horizontal = 14.dp),
        Arrangement.spacedBy(8.dp),
        Alignment.CenterVertically,
    ) {
        if (taken) Icon(Icons.check, colors.inkOf("green"), size = 16.dp)
        Say(clockTime(time), color = if (taken) colors.inkOf("green") else colors.ink, weight = FontWeight.Medium)
    }
}

/** The seven days, each reading as high as it is between the lowest and the highest. */
@Composable
private fun Chart(
    week: Week,
    today: LocalDate,
    open: (Item) -> Unit,
) {
    val w = LocalWords.current
    val pages = pageWords()
    val colors = LocalColors.current
    Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(4.dp), Alignment.Bottom) {
        week.days.forEach { (day, reading) ->
            val isToday = day == today
            val name =
                if (isToday) pages.things_today else day.dayOfWeek.getDisplayName(TextStyle.SHORT, w.locale).removeSuffix(".")
            val value = reading?.value?.let(::written).orEmpty()
            Column(
                Modifier
                    .weight(1f)
                    .heightIn(min = 152.dp)
                    .then(if (reading == null) Modifier else Modifier.clickable(role = Role.Button) { open(reading) })
                    .semantics(mergeDescendants = true) {
                        contentDescription = listOfNotNull(value.ifEmpty { null }, name, reading?.title).joinToString(", ")
                    },
                Arrangement.spacedBy(6.dp, Alignment.Bottom),
                Alignment.CenterHorizontally,
            ) {
                if (reading != null) {
                    Say(value, size = LetterSizes.s13, color = if (isToday) colors.ink else colors.muted, lines = 1)
                    Box(Modifier.size(16.dp).background(if (isToday) colors.blue else colors.outline, CircleShape))
                    Spacer(Modifier.height((CHART_FLOOR + week.heightOf(reading) * CHART_RISE).dp))
                }
                Say(name, size = LetterSizes.s13, color = colors.muted, lines = 1)
            }
        }
    }
}
