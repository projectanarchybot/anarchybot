// The conversations one folder keeps (web/src/folders/FolderPage.svelte).
package anarchy.app.screens

import anarchy.app.MainActivity
import anarchy.app.graph
import anarchy.app.ui.Choice
import anarchy.app.ui.Confirm
import anarchy.app.ui.IconButton
import anarchy.app.ui.Menu
import anarchy.app.ui.NameSheet
import anarchy.app.ui.Say
import anarchy.shared.contract.Command
import anarchy.shared.contract.FolderCommands
import anarchy.shared.generated.Icons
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
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp

@Composable
fun FolderScreen(
    activity: MainActivity,
    state: TeamState,
    way: Way,
    folderId: String,
) {
    val folder = state.workspace?.folders?.find { it.id == folderId }
    // Removed here or elsewhere: there is nothing to show.
    val gone = state.workspace != null && folder == null
    LaunchedEffect(gone) { if (gone) way.back() }
    if (folder == null) return
    val w = LocalWords.current
    val inside =
        state.workspace
            ?.conversations
            .orEmpty()
            .filter { it.folderId == folderId }
    var menu by rememberSaveable { mutableStateOf(false) }
    var renaming by rememberSaveable { mutableStateOf(false) }
    var removing by rememberSaveable { mutableStateOf(false) }
    val more =
        @Composable {
            if (state.participates) IconButton(Icons.ellipsis, w.folders_more(folder.name), { menu = true }, size = 44.dp)
        }

    fun send(command: Command) = activity.graph.tell { write(command) }
    Section(folder.name, way, state, more) {
        LazyColumn(Modifier.fillMaxWidth().weight(1f).padding(horizontal = 16.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
            if (inside.isEmpty()) item { Say(w.folders_empty, color = LocalColors.current.muted) }
            items(inside, key = { it.id }) { one -> ConversationCard(state, one) { way.go(Place.Chat(one.id)) } }
        }
    }
    if (menu) {
        val choices =
            listOf(
                Choice(w.folders_rename, Icons.pencil) { renaming = true },
                Choice(w.folders_remove, Icons.trash, danger = true) { removing = true },
            )
        Menu(folder.name, choices, { menu = false })
    }
    if (renaming) {
        NameSheet(w.folders_rename, folder.name, { renaming = false }) { send(FolderCommands.put(folder.projectId, folder.id, it)) }
    }
    if (removing) {
        Confirm(Icons.trash, w.folders_removeTitle(folder.name), w.folders_removeText, w.folders_remove, {
            removing = false
            send(FolderCommands.remove(folder.id))
        }, { removing = false })
    }
}
