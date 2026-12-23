// The apps this part of the program has, with the way to the settings, which the web has here too.
package anarchy.app.screens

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
import anarchy.shared.state.TeamState
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp

@Composable
fun AppsScreen(
    state: TeamState,
    way: Way,
) {
    val w = LocalWords.current
    val colors = LocalColors.current
    val waiting = state.workspace?.requests?.size ?: 0
    Column(Modifier.fillMaxWidth()) {
        Column(Modifier.weight(1f).verticalScroll(rememberScrollState()).padding(horizontal = 16.dp), Arrangement.spacedBy(14.dp)) {
            Row(Modifier.fillMaxWidth().padding(top = 8.dp), verticalAlignment = Alignment.CenterVertically) {
                Title(w.apps["apps"].orEmpty(), Modifier.weight(1f))
                IconButton(Icons.settings, w.settings, { way.go(Place.Settings) })
            }
            Say(w.appsPage_work, size = LetterSizes.s16, weight = FontWeight.SemiBold)
            // Four columns as on the web: one app for now.
            val look = AppLooks.getValue("conversas")
            Column(
                Modifier
                    .width(84.dp)
                    .clip(RoundedCornerShape(14.dp))
                    .clickable(role = Role.Button) { way.tab(Place.Chats) }
                    .padding(vertical = 6.dp),
                Arrangement.spacedBy(8.dp),
                Alignment.CenterHorizontally,
            ) {
                Icon(look.icon, colors.named(look.color), size = 64.dp, lit = true)
                Say(
                    w.apps["conversas"].orEmpty(),
                    size = LetterSizes.s13,
                    weight = FontWeight.SemiBold,
                    align = TextAlign.Center,
                    lines = 1,
                )
            }
        }
        Tabs(way, waiting)
    }
}
