// While the connection is open anyway, the widgets and the notice of the work follow it.
package anarchy.app.widgets

import anarchy.app.ShareTargets
import anarchy.app.graph
import anarchy.app.notify.Working
import anarchy.shared.link.LinkState
import anarchy.shared.state.Session
import anarchy.shared.state.TeamState
import anarchy.shared.state.stateOf
import android.content.Context
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.collectLatest
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.launch

/** Changes come in bursts: the widgets are drawn once for each. */
private const val SETTLE_MS = 500L

/** What of the team a widget shows: the words of an answer being written are not of it. */
private data class Glimpse(
    val bots: List<Any?>,
    val requests: List<String>,
    val runs: List<Any?>,
    val conversations: List<Any?>,
    val revisions: Pair<Long, Long>?,
    val signedOut: Boolean,
    val hidden: Any?,
)

private fun glimpse(
    state: TeamState,
    now: Long,
) = Glimpse(
    bots = state.bots.map { listOf(it.id, it.name, it.shape, it.color, state.stateOf(it.id, now)) },
    requests =
        state.workspace
            ?.requests
            .orEmpty()
            .map { it.approval.id },
    runs = state.workspace?.runs.orEmpty(),
    conversations =
        state.workspace
            ?.conversations
            .orEmpty()
            .map { it.id to it.title },
    revisions = state.workspace?.let { it.itemsRev to it.calendarRev },
    signedOut = state.link == LinkState.SignedOut,
    hidden = state.arranged.hidden,
)

fun CoroutineScope.follow(
    context: Context,
    session: Session,
) = launch {
    launch {
        session.state.collect { Working.follow(context, session.server.key, it) }
    }
    var revisions: Pair<Long, Long>? = null
    session.state
        .map { glimpse(it, System.currentTimeMillis()) }
        .distinctUntilChanged()
        .collectLatest { seen ->
            delay(SETTLE_MS)
            if (seen.signedOut) context.graph.shelf.forget()
            val changed = revisions != null && revisions != seen.revisions
            revisions = seen.revisions
            if (changed) Looks.soon(context)
            redraw(context)
            ShareTargets.follow(context, session.state.value)
        }
}
