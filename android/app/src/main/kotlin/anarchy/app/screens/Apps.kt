// The apps this part of the program has, with the way to the settings, which the web has here too.
package anarchy.app.screens

import anarchy.app.MainActivity
import anarchy.app.graph
import anarchy.app.ui.Count
import anarchy.app.ui.IconButton
import anarchy.app.ui.Say
import anarchy.app.ui.Title
import anarchy.shared.generated.AppLooks
import anarchy.shared.generated.Icons
import anarchy.shared.generated.LetterSizes
import anarchy.shared.look.Icon
import anarchy.shared.look.LocalColors
import anarchy.shared.look.LocalWords
import anarchy.shared.look.named
import anarchy.shared.state.Questions
import anarchy.shared.state.TeamState
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp

@Composable
fun AppsScreen(
    activity: MainActivity,
    state: TeamState,
    way: Way,
) {
    val w = LocalWords.current
    val waiting = state.workspace?.requests?.size ?: 0
    LaunchedEffect(state.workspace?.itemsRev) { activity.graph.tell { read(Questions.cards("waiting")) } }
    val cards = remember(state.read, state.writes) { state.things("cards:waiting").count { it.stage == "waiting" } }
    Column(Modifier.fillMaxWidth()) {
        Column(Modifier.weight(1f).verticalScroll(rememberScrollState()).padding(horizontal = 16.dp), Arrangement.spacedBy(14.dp)) {
            Row(Modifier.fillMaxWidth().padding(top = 8.dp), verticalAlignment = Alignment.CenterVertically) {
                Title(w.apps["apps"].orEmpty(), Modifier.weight(1f))
                IconButton(Icons.settings, w.settings, { way.go(Place.Settings) })
            }
            Section(w.appsPage_work) {
                App("conversas", waiting) { way.tab(Place.Chats) }
                App("quadro", cards) { way.tab(Place.Board) }
            }
            Section(w.appsPage_life) { App("agenda") { way.go(Place.Agenda) } }
        }
        Tabs(way, waiting)
    }
}

/** Four apps to a line, as on the web. */
@Composable
private fun Section(
    title: String,
    apps: @Composable () -> Unit,
) {
    Say(title, size = LetterSizes.s16, weight = FontWeight.SemiBold)
    FlowRow(Modifier.fillMaxWidth(), Arrangement.spacedBy(8.dp), Arrangement.spacedBy(8.dp), maxItemsInEachRow = 4) { apps() }
}

/** One app: its drawing, its name and, at the corner, how much in it waits for the person. */
@Composable
private fun App(
    key: String,
    waiting: Int = 0,
    open: () -> Unit,
) {
    val w = LocalWords.current
    val colors = LocalColors.current
    val look = AppLooks.getValue(key)
    Box(
        Modifier
            .width(84.dp)
            .clip(RoundedCornerShape(14.dp))
            .clickable(role = Role.Button, onClick = open)
            .semantics { if (waiting > 0) stateDescription = "$waiting ${w.waitingForYou}" }
            .padding(vertical = 6.dp),
    ) {
        Column(Modifier.fillMaxWidth(), Arrangement.spacedBy(8.dp), Alignment.CenterHorizontally) {
            Icon(look.icon, colors.named(look.color), size = 64.dp, lit = true)
            Say(w.apps[key].orEmpty(), size = LetterSizes.s13, weight = FontWeight.SemiBold, align = TextAlign.Center, lines = 1)
        }
        if (waiting > 0) Count(waiting, Modifier.align(Alignment.TopEnd))
    }
}
