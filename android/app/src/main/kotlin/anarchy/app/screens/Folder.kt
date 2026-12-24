// The conversations one folder keeps (web/src/folders/FolderPage.svelte).
package anarchy.app.screens

import anarchy.app.ui.Say
import anarchy.shared.look.LocalColors
import anarchy.shared.look.LocalWords
import anarchy.shared.state.TeamState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp

@Composable
fun FolderScreen(
    state: TeamState,
    way: Way,
    folderId: String,
) {
    val folder = state.workspace?.folders?.find { it.id == folderId }
    // Removed here or elsewhere: there is nothing to show.
    LaunchedEffect(folder == null) { if (folder == null) way.back() }
    if (folder == null) return
    val inside =
        state.workspace
            ?.conversations
            .orEmpty()
            .filter { it.folderId == folderId }
    Section(folder.name, way, state) {
        LazyColumn(Modifier.fillMaxWidth().weight(1f).padding(horizontal = 16.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
            if (inside.isEmpty()) item { Say(LocalWords.current.folders_empty, color = LocalColors.current.muted) }
            items(inside, key = { it.id }) { one -> ConversationCard(state, one) { way.go(Place.Chat(one.id)) } }
        }
    }
}
