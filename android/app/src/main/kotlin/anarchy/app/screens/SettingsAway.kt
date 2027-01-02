// "Ausência", under who one is: until when, who answers the requests meanwhile and whether routines go
// on (web/src/settings/OutCard.svelte and OutDialog.svelte).
package anarchy.app.screens

import anarchy.app.MainActivity
import anarchy.app.ui.Button
import anarchy.app.ui.Card
import anarchy.app.ui.Entry
import anarchy.app.ui.Pick
import anarchy.app.ui.Sheet
import anarchy.app.ui.Submit
import anarchy.app.ui.Switch
import anarchy.app.ui.dayPicker
import anarchy.app.ui.shortDay
import anarchy.shared.contract.MineCommands
import anarchy.shared.contract.StandIns
import anarchy.shared.look.LocalWords
import anarchy.shared.look.pageWords
import anarchy.shared.state.TeamState
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import java.time.LocalDate
import java.time.ZoneId

/** Another person by their name; who asks, as "you". */
@Composable
private fun TeamState.said(id: String): String =
    workspace?.people?.find { it.id == id && it.id != workspace?.me?.id }?.name ?: LocalWords.current.you

@Composable
internal fun AwayCard(
    activity: MainActivity,
    state: TeamState,
) {
    val w = LocalWords.current
    val pages = pageWords()
    val told = told(activity, MineCommands.away(), "standIns", StandIns.serializer())
    val away = told.value ?: return
    var choosing by rememberSaveable { mutableStateOf(false) }
    var failure by rememberSaveable { mutableStateOf("") }
    val mine = away.mine?.takeIf { it.until > System.currentTimeMillis() }

    fun again() = told.answer.ask(activity, w, MineCommands.away(), "standIns", StandIns.serializer())

    val line =
        if (mine == null) {
            pages.outOfOffice_lineShort
        } else {
            val delegate = mine.delegate
            val who =
                when {
                    delegate == null -> pages.outOfOffice_nobodyAnswers
                    mine.accepted -> pages.outOfOffice_answers(state.said(delegate))
                    else -> pages.outOfOffice_waitingYes(state.said(delegate))
                }
            "${pages.outOfOffice_away(w.shortDay(dayOf(mine.until)))} · $who"
        }
    Card {
        Failure(failure)
        Entry(pages.outOfOffice_title, line, end = {
            if (mine == null) {
                Button(pages.outOfOffice_set, { choosing = true }, Modifier.testTag("setAway"), height = BUTTON)
            } else {
                Button(pages.outOfOffice_back, {
                    failure = ""
                    activity.change(MineCommands.comeBack(), { failure = it }) { again() }
                }, Modifier.testTag("comeBack"), height = BUTTON)
            }
        })
    }
    if (!choosing) return
    val tomorrow = LocalDate.now().plusDays(1)
    var back by rememberSaveable { mutableStateOf(tomorrow.toString()) }
    var delegate by rememberSaveable { mutableStateOf("") }
    var routines by rememberSaveable { mutableStateOf(true) }
    var refused by rememberSaveable { mutableStateOf("") }
    val day = LocalDate.parse(back)
    val past = day.isBefore(tomorrow)
    val pick = dayPicker(back) { back = it }
    Sheet(pages.outOfOffice_title, { choosing = false }) {
        Failure(if (past) pages.outOfOffice_pastDay else refused)
        Entry(pages.outOfOffice_until, w.shortDay(day), end = {
            Button(pages.settingsPage_change, pick, Modifier.testTag("awayDay"), height = BUTTON)
        })
        if (away.helpers.isNotEmpty()) {
            val options = listOf("" to pages.outOfOffice_noDelegate) + away.helpers.map { it to state.said(it) }
            Pick(pages.outOfOffice_delegate, options, delegate) { delegate = it }
        }
        Switch(pages.outOfOffice_routines, routines, pages.outOfOffice_routinesHelp) { routines = it }
        Submit(pages.outOfOffice_start, {
            // The day of the return begins here, where the person is.
            val until = day.atStartOfDay(ZoneId.systemDefault()).toInstant().toEpochMilli()
            activity.change(MineCommands.goAway(until, delegate.ifEmpty { null }, routines), { refused = it }) {
                again()
                choosing = false
            }
        }, Modifier.fillMaxWidth().testTag("startAway"), enabled = !past)
    }
}
