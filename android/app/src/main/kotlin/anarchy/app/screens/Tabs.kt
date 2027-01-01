// The bar at the foot of the screens one goes between.
package anarchy.app.screens

import anarchy.app.ui.Count
import anarchy.app.ui.Header
import anarchy.app.ui.Say
import anarchy.shared.generated.AppLooks
import anarchy.shared.generated.LetterSizes
import anarchy.shared.look.Icon
import anarchy.shared.look.LocalColors
import anarchy.shared.look.LocalWords
import anarchy.shared.look.named
import anarchy.shared.state.TeamState
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp

private val TABS = listOf("inicio" to Place.Home, "conversas" to Place.Chats, "quadro" to Place.Board, "apps" to Place.Apps)

/** The tab a page reached from another marks, as `marked` of the web: settings are of none. */
private fun tabOf(here: Place): Place? =
    when (here) {
        Place.Agenda, is Place.Page -> Place.Apps
        is Place.Folder -> Place.Chats
        is Place.Settings -> null
        else -> here
    }

/** A page reached from a tab: its title, what scrolls under it, and the bar of sections. */
@Composable
fun Section(
    title: String,
    way: Way,
    state: TeamState,
    actions: @Composable () -> Unit = {},
    content: @Composable ColumnScope.() -> Unit,
) {
    Column(Modifier.fillMaxSize()) {
        Header(title, way::back, section = true, actions = actions)
        content()
        Tabs(way, state.workspace?.requests?.size ?: 0)
    }
}

@Composable
fun Tabs(
    way: Way,
    waiting: Int,
) {
    val colors = LocalColors.current
    val w = LocalWords.current
    Row(
        Modifier
            .fillMaxWidth()
            .padding(horizontal = 12.dp, vertical = 8.dp)
            .background(colors.panel, CircleShape)
            .border(1.dp, colors.line, CircleShape)
            .padding(7.dp)
            .selectableGroup(),
        Arrangement.spacedBy(4.dp),
    ) {
        TABS.forEach { (key, place) ->
            val look = AppLooks.getValue(key)
            val current = tabOf(way.here) == place
            val count = if (place == Place.Home) waiting else 0
            Box(
                Modifier
                    .weight(1f)
                    .heightIn(min = 50.dp)
                    .clip(CircleShape)
                    // Over the glass of the menu, a second coat of it would cloud the others.
                    .background(if (current) colors.field else Color.Transparent)
                    .selectable(current, role = Role.Tab) { way.tab(place) }
                    .semantics { if (count > 0) stateDescription = "$count ${w.waitingForYou}" },
                Alignment.Center,
            ) {
                // Room at the sides: the round ends of the tab would cut a name as wide as it.
                Column(Modifier.padding(horizontal = 6.dp), Arrangement.spacedBy(2.dp), Alignment.CenterHorizontally) {
                    Icon(look.icon, if (current) colors.named(look.color) else colors.muted, size = 20.dp, lit = current)
                    Say(
                        w.apps[key].orEmpty(),
                        size = LetterSizes.s12,
                        color = if (current) colors.ink else colors.muted,
                        weight = if (current) FontWeight.SemiBold else FontWeight.Medium,
                        lines = 1,
                        fitted = true,
                    )
                }
                if (count > 0) Count(count, Modifier.align(Alignment.TopCenter).offset(x = 18.dp, y = 2.dp))
            }
        }
    }
}
