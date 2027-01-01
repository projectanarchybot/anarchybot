// What the agenda is for in one sentence and the way to link one, as web/src/linking on a phone.
package anarchy.app.screens

import anarchy.app.MainActivity
import anarchy.app.graph
import anarchy.app.ui.Button
import anarchy.app.ui.Card
import anarchy.app.ui.Confirm
import anarchy.app.ui.Field
import anarchy.app.ui.Header
import anarchy.app.ui.Look
import anarchy.app.ui.Say
import anarchy.app.ui.Submit
import anarchy.shared.contract.Calendar
import anarchy.shared.contract.Command
import anarchy.shared.contract.Commands
import anarchy.shared.generated.AppLooks
import anarchy.shared.generated.Icons
import anarchy.shared.generated.LetterSizes
import anarchy.shared.look.Icon
import anarchy.shared.look.LocalColors
import anarchy.shared.look.LocalWords
import anarchy.shared.look.named
import anarchy.shared.state.TeamState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put

/** `back` leaves the screen, `done` goes to the days once a calendar is linked. */
@Composable
fun CalendarLink(
    activity: MainActivity,
    state: TeamState,
    calendars: List<Calendar>,
    back: () -> Unit,
    askForHelp: () -> Unit,
    done: () -> Unit,
) {
    val w = LocalWords.current
    val colors = LocalColors.current
    val look = AppLooks.getValue("agenda")
    var other by remember { mutableStateOf(false) }
    // A password is typed here: none of this is kept on the device, not even to turn the screen.
    var address by remember { mutableStateOf("") }
    var user by remember { mutableStateOf("") }
    var password by remember { mutableStateOf("") }
    var how by remember { mutableStateOf(false) }
    var busy by remember { mutableStateOf(false) }
    var failed by remember { mutableStateOf("") }
    // The program looked and found no server of this account.
    var lost by remember { mutableStateOf(false) }
    var unlinking by remember { mutableStateOf<Calendar?>(null) }
    DisposableEffect(Unit) {
        activity.secret(true)
        onDispose { activity.secret(false) }
    }

    fun put(
        command: Command,
        then: () -> Unit = {},
    ) {
        busy = true
        failed = ""
        lost = false
        activity.graph.tell {
            ask(command) { reply ->
                busy = false
                if (reply.error == null) {
                    then()
                } else {
                    lost = other && reply.reason == "missing"
                    failed = if (lost) w.linking_calendarNotFound else w.refusal[reply.reason] ?: w.linking_failed
                }
            }
        }
    }

    fun link() {
        val calendar =
            buildJsonObject {
                put("kind", if (other) "caldav" else "ics")
                put("address", if (other) "" else address.trim())
                if (other) {
                    put("user", user)
                    put("password", password)
                }
            }
        put(Commands.addCalendar(calendar), done)
    }

    Column(Modifier.fillMaxWidth()) {
        Header(w.linking_calendarTitle, back)
        Column(
            Modifier.weight(1f).verticalScroll(rememberScrollState()).padding(horizontal = 16.dp),
            Arrangement.spacedBy(14.dp),
        ) {
            Icon(look.icon, colors.named(look.color), size = 64.dp, lit = true)
            Say(w.linking_calendarNote, color = colors.muted)
            if (!state.watches) {
                if (calendars.isNotEmpty()) Say(w.linking_linked, size = LetterSizes.s13, color = colors.muted)
                calendars.forEach { one ->
                    Card(radius = 20.dp) {
                        Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(12.dp), Alignment.CenterVertically) {
                            Column(Modifier.weight(1f)) {
                                Say(one.name, weight = FontWeight.SemiBold, lines = 1)
                                Say(one.host, size = LetterSizes.s13, color = colors.muted, lines = 1)
                            }
                            Button(w.linking_unlink, { unlinking = one }, height = 44.dp)
                        }
                        one.error?.let {
                            Say(w.linking_errors[it] ?: it, size = LetterSizes.s13, color = colors.orangeInk)
                            Button(w.linking_retry, { put(Commands.refreshCalendars()) }, look = Look.Quiet, height = 44.dp)
                        }
                    }
                }
                Failure(failed)
                if (lost) Button(w.linking_askBot, askForHelp, height = 44.dp)
                if (other) {
                    Label(w.linking_user)
                    Field(user, { user = it }, w.linking_user)
                    Label(w.linking_password)
                    Field(password, { password = it }, w.linking_password, keyboard = KeyboardType.Password, hidden = true)
                    Label(w.linking_passwordHelp)
                    Button(w.linking_how, { how = !how }, look = Look.Quiet, height = 44.dp)
                    if (how) Label(w.linking_howText)
                } else {
                    Label(w.linking_address)
                    Field(
                        address,
                        { address = it },
                        w.linking_address,
                        Modifier.testTag("calendarAddress"),
                        keyboard = KeyboardType.Uri,
                    )
                    Label(w.linking_addressHelp)
                }
            }
        }
        if (!state.watches) {
            Column(Modifier.padding(start = 16.dp, end = 16.dp, top = 12.dp, bottom = 20.dp), Arrangement.spacedBy(8.dp)) {
                val filled = if (other) user.isNotBlank() && password.isNotEmpty() else address.isNotBlank()
                Submit(if (busy) w.linking_linking else w.linking_link, ::link, enabled = filled && !busy)
                Button(
                    if (other) w.linking_back else w.linking_other,
                    { other = !other },
                    Modifier.fillMaxWidth(),
                    Look.Quiet,
                )
            }
        }
    }
    unlinking?.let { one ->
        Confirm(
            Icons.trash,
            w.linking_removeTitle(one.name),
            w.linking_removeText,
            w.linking_remove(one.name),
            { put(Commands.removeCalendar(one.id)) },
            { unlinking = null },
        )
    }
}
