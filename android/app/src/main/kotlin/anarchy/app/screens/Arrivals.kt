// "É você entrando?": somebody came with the account to this computer and waits for who is already
// in (web/src/anywhere/ArrivalDialog.svelte).
package anarchy.app.screens

import anarchy.app.MainActivity
import anarchy.app.graph
import anarchy.app.ui.Button
import anarchy.app.ui.Card
import anarchy.app.ui.Look
import anarchy.app.ui.Say
import anarchy.app.ui.Sheet
import anarchy.shared.contract.Arrival
import anarchy.shared.contract.Commands
import anarchy.shared.generated.Icons
import anarchy.shared.generated.LetterSizes
import anarchy.shared.generated.PageWords
import anarchy.shared.look.Icon
import anarchy.shared.look.LocalColors
import anarchy.shared.look.pageWords
import anarchy.shared.state.TeamState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp

/** The kind of the device, by the system it speaks of. */
fun PageWords.deviceKind(arrival: Arrival): String = arrival_device[arrival.device.substringAfterLast(" · ")] ?: arrival_otherDevice

@Composable
fun Arrivals(
    activity: MainActivity,
    state: TeamState,
) {
    if (!state.owns) return
    val arrivals =
        state.workspace
            ?.anywhere
            ?.arrivals
            .orEmpty()
    // Closed without an answer: who came still waits.
    var left by remember { mutableStateOf(emptySet<String>()) }
    val one = arrivals.firstOrNull { it.id !in left } ?: return
    val pages = pageWords()
    val colors = LocalColors.current
    var failure by remember(one.id) { mutableStateOf("") }
    val words = activity.graph.words()

    fun answer(yes: Boolean) {
        activity.graph.tell {
            askOnce(Commands.answerArrival(one.id, yes)) { reply ->
                if (reply.error != null) failure = words.refusal[reply.reason] ?: reply.error.orEmpty()
            }
        }
    }

    Sheet(pages.arrival_title, { left = left + one.id }) {
        Card(edge = colors.field, padding = 14.dp) {
            Row(horizontalArrangement = Arrangement.spacedBy(12.dp), verticalAlignment = Alignment.CenterVertically) {
                Icon(Icons.smartphone, colors.violet, size = 36.dp, lit = true)
                Column(Modifier.weight(1f)) {
                    Say(pages.deviceKind(one), weight = FontWeight.SemiBold)
                    Say(
                        one.near?.let(pages::arrival_near) ?: pages.arrival_now,
                        size = LetterSizes.s13,
                        color = colors.muted,
                    )
                }
            }
        }
        Say(pages.arrival_text, color = colors.muted)
        Failure(failure)
        Row(Modifier.fillMaxWidth().padding(top = 4.dp), Arrangement.spacedBy(8.dp, Alignment.End)) {
            Button(pages.arrival_notMine, { answer(false) }, look = Look.Quiet)
            Button(pages.arrival_mine, { answer(true) }, Modifier.testTag("arrivalYes"), Look.Strong)
        }
    }
}
