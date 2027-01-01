// What a long press on a line of the list offers: its place, its notices, its folder and out of sight,
// as web/src/shell/Arrange.svelte.
package anarchy.app.screens

import anarchy.app.MainActivity
import anarchy.app.graph
import anarchy.app.ui.Choice
import anarchy.app.ui.Menu
import anarchy.app.ui.Option
import anarchy.app.ui.Say
import anarchy.app.ui.Segmented
import anarchy.app.ui.Sheet
import anarchy.app.ui.Submit
import anarchy.shared.contract.Command
import anarchy.shared.contract.Commands
import anarchy.shared.generated.LetterSizes
import anarchy.shared.look.LocalColors
import anarchy.shared.look.LocalWords
import anarchy.shared.state.TeamState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import kotlinx.serialization.Serializable

/** One line that can be moved. `rows` are those it moves among, in the order they are in. */
@Serializable
class Movable(
    /** `bot` or `group`. */
    val kind: String,
    val id: String,
    val name: String,
    /** What is marked as not read. Nothing for a bot never spoken to. */
    val conversationId: String?,
    val rows: List<String>,
)

private class Spot(
    val before: String?,
    val pinned: Boolean,
)

/** Where each move takes the line. One that would change nothing is left out (shell/arranging.ts). */
private fun moves(
    line: Movable,
    pinned: Set<String>,
): List<Pair<Int, Spot>> {
    val at = line.rows.indexOf(line.id)
    val others = line.rows - line.id
    val isPinned = line.id in pinned
    val top = others.count { it in pinned }

    fun to(
        index: Int,
        stays: Boolean,
    ) = Spot(others.getOrNull(index), stays)
    val above = line.rows.getOrNull(at - 1)
    val below = line.rows.getOrNull(at + 1)
    // The groups that are not pinned go by when they were last used: nothing else orders them.
    val free = line.kind != "group" || isPinned
    return listOfNotNull(
        if (isPinned) null else 0 to to(top, true),
        if (isPinned) 1 to to(top, false) else null,
        above?.takeIf { free }?.let { 2 to to(at - 1, it in pinned) },
        below?.takeIf { free && (line.kind != "group" || it in pinned) }?.let { 3 to to(at + 1, it in pinned) },
    )
}

private fun MainActivity.write(command: Command) = graph.tell { write(command) }

@Composable
fun ArrangeMenu(
    activity: MainActivity,
    state: TeamState,
    line: Movable,
    onClose: () -> Unit,
) {
    val w = LocalWords.current
    var asking by rememberSaveable { mutableStateOf("") }
    val order = state.arranged
    val folders = if (line.kind == "bot") state.workspace?.folders.orEmpty() else emptyList()
    when (asking) {
        "mute" -> MuteSheet(activity, line, onClose)
        "folder" -> FolderSheet(activity, state, line, onClose)
        else -> {
            val pinned =
                order.bots
                    .filter { it.pinned }
                    .map { it.id }
                    .toSet() + order.groups
            val names = listOf(w.arrange_pin, w.arrange_unpin, w.board_up, w.board_down)
            val moved =
                moves(line, pinned).map { (name, place) ->
                    Choice(names[name]) { activity.write(Commands.arrange(line.kind, line.id, place.pinned, place.before)) }
                }
            val unread =
                line.conversationId?.let { conversation ->
                    val marked = conversation in order.unread
                    Choice(if (marked) w.arrange_seen else w.arrange_unread) {
                        activity.write(Commands.arrange("unread", conversation, !marked))
                    }
                }
            val now = System.currentTimeMillis()
            val silent = order.muted.any { one -> one.id == line.id && one.until?.let { it > now } != false }
            val notices =
                if (silent) {
                    Choice(w.contacts_unmute) { activity.write(Commands.mute(line.kind, line.id)) }
                } else {
                    Choice(w.contacts_mute) { asking = "mute" }
                }
            val keep = if (folders.isEmpty()) null else Choice(w.contacts_keep) { asking = "folder" }
            val hide =
                if (line.kind == "bot" && !state.watches) {
                    Choice(w.teamCare_hide) { activity.write(Commands.hide(listOf(line.id), true)) }
                } else {
                    null
                }
            // What opens another sheet stays until that one closes.
            val choices = moved + listOfNotNull(unread, notices, keep, hide)
            Menu(w.arrange_more(line.name), choices, { if (asking.isEmpty()) onClose() })
        }
    }
}

@Composable
private fun MuteSheet(
    activity: MainActivity,
    line: Movable,
    onClose: () -> Unit,
) {
    val w = LocalWords.current
    var lasting by rememberSaveable { mutableStateOf("today") }
    Sheet(w.contacts_muteTitle(line.name), onClose) {
        val options = listOf("hour" to w.contacts_hour, "today" to w.contacts_today, "always" to w.contacts_always)
        Segmented(w.contacts_lasting, options, lasting, { lasting = it })
        Say(w.contacts_stillAsks, size = LetterSizes.s13, color = LocalColors.current.muted)
        Submit(w.contacts_mute, {
            activity.write(Commands.mute(line.kind, line.id, lasting))
            onClose()
        })
    }
}

@Composable
private fun FolderSheet(
    activity: MainActivity,
    state: TeamState,
    line: Movable,
    onClose: () -> Unit,
) {
    val current =
        state.arranged.shelved
            .find { it.id == line.id }
            ?.folder
    KeepIn(state, current, onClose) { activity.write(Commands.shelve(line.id, it)) }
}

/** Where a bot or a conversation is kept: `move` is told the folder chosen, or nothing for none. */
@Composable
internal fun KeepIn(
    state: TeamState,
    current: String?,
    onClose: () -> Unit,
    move: (String?) -> Unit,
) {
    val w = LocalWords.current
    var chosen by rememberSaveable { mutableStateOf(current) }
    Sheet(w.folders_keepIn, onClose) {
        Option(w.folders_none, chosen == null, { chosen = null })
        state.workspace?.folders.orEmpty().forEach { folder ->
            Option(folder.name, chosen == folder.id, { chosen = folder.id })
        }
        Submit(w.form_save, {
            move(chosen)
            onClose()
        })
    }
}
