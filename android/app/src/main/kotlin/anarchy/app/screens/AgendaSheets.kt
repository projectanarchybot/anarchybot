// What a thing of the agenda says when it is opened, and the form that makes or changes one.
package anarchy.app.screens

import anarchy.app.MainActivity
import anarchy.app.graph
import anarchy.app.ui.Button
import anarchy.app.ui.Field
import anarchy.app.ui.IconButton
import anarchy.app.ui.Look
import anarchy.app.ui.Option
import anarchy.app.ui.Say
import anarchy.app.ui.Sheet
import anarchy.app.ui.Submit
import anarchy.app.ui.Title
import anarchy.app.ui.dayFor
import anarchy.app.ui.dayPicker
import anarchy.app.ui.timePicker
import anarchy.shared.contract.Calendar
import anarchy.shared.contract.Commands
import anarchy.shared.generated.Art
import anarchy.shared.generated.Icons
import anarchy.shared.generated.LetterSizes
import anarchy.shared.look.Icon
import anarchy.shared.look.LocalColors
import anarchy.shared.look.LocalWords
import anarchy.shared.state.newId
import androidx.compose.foundation.layout.Arrangement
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
import androidx.compose.ui.unit.dp
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import java.time.Instant
import java.time.ZoneId
import java.time.format.DateTimeFormatter

/** Only those that take events. */
private const val WRITABLE = "caldav"

private val CLOCK = DateTimeFormatter.ofPattern("HH:mm")

private fun clock(at: Long): String = CLOCK.format(Instant.ofEpochMilli(at).atZone(ZoneId.systemDefault()))

/** `change` and `takeOut` are missing for what is only read. */
@Composable
fun EntrySheet(
    entry: Entry,
    change: (() -> Unit)?,
    takeOut: (() -> Unit)?,
    onClose: () -> Unit,
) {
    val w = LocalWords.current
    val colors = LocalColors.current
    Sheet(w.agendaPage_details, onClose, titled = false) {
        Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
            Say(whenIs(entry), Modifier.weight(1f), LetterSizes.s13, colors.muted)
            IconButton(Icons.x, w.close, onClose, size = 44.dp)
        }
        Title(entry.title, size = LetterSizes.s20)

        @Composable
        fun line(
            art: Art,
            text: String,
        ) = Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(10.dp), Alignment.CenterVertically) {
            Icon(art, colors.muted)
            Say(text, Modifier.weight(1f))
        }
        entry.event
            ?.place
            ?.takeIf { it.isNotEmpty() }
            ?.let { line(Icons.mapPin, it) }
        (entry.event?.notes ?: entry.item?.text)?.takeIf { it.isNotEmpty() }?.let { line(Icons.fileText, it) }
        line(Icons.calendar, entry.event?.let { w.agendaPage_calendarNamed(it.calendar) } ?: w.agendaPage_ours)
        if (change != null && takeOut != null) {
            Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(8.dp)) {
                Button(
                    w.agendaPage_change,
                    {
                        onClose()
                        change()
                    },
                    Modifier.weight(1f),
                    height = 44.dp,
                )
                Button(w.agendaPage_takeOut, takeOut, Modifier.weight(1f), height = 44.dp)
            }
        }
    }
}

/** A day or an hour, chosen by the picker of the system; one that may be left out has a way to clear it. */
@Composable
private fun Picked(
    label: String,
    shown: String,
    pick: () -> Unit,
    modifier: Modifier = Modifier,
    clear: (() -> Unit)? = null,
) {
    Label(label)
    Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(8.dp)) {
        Button(shown.ifEmpty { label }, pick, modifier.weight(1f))
        if (clear != null && shown.isNotEmpty()) Button(LocalWords.current.remove, clear, look = Look.Quiet)
    }
}

/** `entry` is what is changed; without it something new is made, on `first` to begin with. */
@Composable
fun EventSheet(
    activity: MainActivity,
    calendars: List<Calendar>,
    entry: Entry?,
    first: String,
    onClose: () -> Unit,
) {
    val w = LocalWords.current
    val colors = LocalColors.current
    // What it opened with, not what arrives while it is filled in.
    val start = remember { entry }
    val writable = remember { calendars.filter { it.kind == WRITABLE } }
    var title by rememberSaveable { mutableStateOf(start?.title.orEmpty()) }
    // The name of a calendar, or nothing for a reminder kept here.
    var where by rememberSaveable {
        mutableStateOf(if (start == null) writable.firstOrNull()?.name.orEmpty() else start.event?.calendar.orEmpty())
    }
    var day by rememberSaveable { mutableStateOf(start?.day ?: first) }
    var from by rememberSaveable { mutableStateOf(start?.takeIf { !it.allDay }?.let { clock(it.startAt) }.orEmpty()) }
    var to by rememberSaveable {
        mutableStateOf(start?.takeIf { !it.allDay && it.event != null }?.let { clock(it.endAt) }.orEmpty())
    }
    var place by rememberSaveable { mutableStateOf(start?.event?.place.orEmpty()) }
    var notes by rememberSaveable { mutableStateOf(start?.event?.notes ?: start?.item?.text.orEmpty()) }
    val ours = where.isEmpty()
    val pickDay = dayPicker(day) { day = it }
    val pickFrom = timePicker(from) { from = it }
    val pickTo = timePicker(to) { to = it }

    fun save() {
        val begins = if (from.isEmpty()) day else "${day}T$from"
        val command =
            if (ours) {
                Commands.saveItem(
                    buildJsonObject {
                        put("title", title.trim())
                        put("text", notes.trim())
                        put("date", begins)
                        put("id", start?.item?.id ?: newId())
                        put("version", start?.item?.version ?: 0)
                        if (start?.item == null) put("kind", "reminder")
                    },
                )
            } else {
                Commands.putEvent(
                    buildJsonObject {
                        put("title", title.trim())
                        put("start", begins)
                        if (to.isNotEmpty() && from.isNotEmpty()) put("end", "${day}T$to")
                        put("place", place.trim())
                        put("notes", notes.trim())
                        val event = start?.event
                        if (event == null) put("calendar", where) else put("id", event.id)
                    },
                )
            }
        activity.graph.tell { write(command) }
        onClose()
    }
    Sheet(if (start == null) w.agendaPage_newTitle else w.agendaPage_changeTitle, onClose) {
        Label(w.form_name)
        Field(title, { title = it.take(TITLE_MOST) }, w.form_name, Modifier.testTag("eventName"))
        if (start == null && writable.isNotEmpty()) {
            Label(w.agendaPage_where)
            writable.forEach { one -> Option(one.name, where == one.name, { where = one.name }) }
            Option(w.agendaPage_ours, ours, { where = "" })
        }
        Picked(w.agendaPage_day, w.dayFor(day), pickDay)
        Picked(w.agendaPage_from, from, pickFrom, Modifier.testTag("eventFrom")) { from = "" }
        if (!ours) {
            Picked(w.agendaPage_to, to, pickTo) { to = "" }
            Label(w.agendaPage_place)
            Field(place, { place = it }, w.agendaPage_place)
        }
        Label(w.agendaPage_notes)
        Field(notes, { notes = it }, w.agendaPage_notes, lines = 4)
        if (start?.event?.repeats == true) Say(w.agendaPage_repeats, size = LetterSizes.s13, color = colors.muted)
        Submit(w.form_save, ::save, Modifier.testTag("saveEvent"), enabled = title.isNotBlank() && day.isNotEmpty())
    }
}
