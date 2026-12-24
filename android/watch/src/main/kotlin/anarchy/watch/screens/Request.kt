// A request of a bot, answered by "Pode" or "Não" when the line shown is enough to say.
package anarchy.watch.screens

import anarchy.shared.contract.Request
import anarchy.shared.glance.ANSWERED_FROM_OUTSIDE
import anarchy.shared.look.LocalWords
import anarchy.watch.Page
import anarchy.watch.notify.answer
import anarchy.watch.ui.Both
import anarchy.watch.ui.Colors
import anarchy.watch.ui.Pill
import anarchy.watch.ui.Say
import anarchy.watch.ui.Screen
import anarchy.watch.ui.Strong
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.ui.unit.dp

/** A detail longer than this is read on the phone before it is answered. */
private const val MOST_SHOWN = 140

/** A step of a flow is also a yes or a no, when it offers no way to choose. */
private val ANSWERED_HERE = ANSWERED_FROM_OUTSIDE + "step"

private fun Request.detail() = approval.command ?: approval.target

private fun Request.atAGlance() = approval.kind in ANSWERED_HERE && detail().length <= MOST_SHOWN && '\n' !in detail()

@Composable
fun Here.RequestScreen(approvalId: String) {
    val w = LocalWords.current
    val request = state.workspace?.requests?.find { it.approval.id == approvalId }
    // Answered somewhere else: there is nothing left to say.
    LaunchedEffect(request == null) { if (request == null) pages.back() }
    if (request == null) return
    val place = "#/conversa/${request.conversationId}"
    if (!request.atAGlance()) {
        OnPhone(w.app_watch_needsPhone, place)
        return
    }

    fun say(answer: String) {
        graph.answer(request.approval.id, answer, request.conversationId) { refused ->
            if (refused) pages.replace(Page.Phone(w.app_watch_needsPhone, place))
        }
        pages.back()
    }

    val title =
        if (request.approval.kind == "press") w.mayISend else w.requestNames[request.approval.kind] ?: request.approval.kind
    Screen(gap = 9.dp) {
        Face(state.agent(request.agentId), 52.dp, "waiting")
        Strong(title, 17f, 23f)
        Say(request.detail(), 14f, 19f, Colors.muted)
        Both {
            Pill(w.app_watch_mayNot) { say("refuse") }
            Pill(w.app_watch_may, strong = true) { say("once") }
        }
    }
}
