// Everything that waits for the person, which a notice leads to.
package anarchy.app.screens

import anarchy.app.MainActivity
import anarchy.app.ui.Header
import anarchy.app.ui.Say
import anarchy.shared.look.LocalColors
import anarchy.shared.look.LocalWords
import anarchy.shared.state.TeamState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp

@Composable
fun RequestsScreen(
    activity: MainActivity,
    state: TeamState,
    way: Way,
) {
    val w = LocalWords.current
    val requests = state.workspace?.requests.orEmpty()
    Header(w.app_channelRequests, way::back)
    LazyColumn(Modifier.fillMaxSize().padding(horizontal = 16.dp), verticalArrangement = Arrangement.spacedBy(14.dp)) {
        if (requests.isEmpty()) item { Say(w.app_noRequests, color = LocalColors.current.muted) }
        requestCards(activity, state, way)
    }
}

/** The requests that wait, the first of them marked: the same on the first screen. */
fun LazyListScope.requestCards(
    activity: MainActivity,
    state: TeamState,
    way: Way,
) = itemsIndexed(state.workspace?.requests.orEmpty(), key = { _, request -> request.approval.id }) { index, request ->
    RequestCard(activity, state, request, index == 0) { way.go(Place.Chat(request.conversationId)) }
}
