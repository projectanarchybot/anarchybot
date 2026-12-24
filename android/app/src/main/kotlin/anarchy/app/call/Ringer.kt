// A bot that calls, told to the system as a call that comes in. The server only rings for what the
// person said may call, and while they are on no other call.
package anarchy.app.call

import anarchy.app.graph
import anarchy.app.wear.Watch
import anarchy.shared.contract.Ringing
import anarchy.shared.link.Rung
import anarchy.shared.state.Session
import android.content.Context
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.launch

/** Rings as the server of this session does. */
fun rings(
    context: Context,
    scope: CoroutineScope,
    session: Session,
) {
    scope.launch {
        var rang: String? = null
        session.state.map { it.phone.ringing }.distinctUntilChanged().collect { ringing ->
            // Taken or refused anywhere, or too late: the watch stops at once.
            rang?.takeIf { it != ringing?.id }?.let { Watch.rangOver(context, it) }
            rang = ringing?.id
            if (ringing != null) {
                take(context, ringing, answered = false)
                Watch.rings(
                    context,
                    Rung(
                        ringing,
                        session.state.value
                            .agent(ringing.agentId)
                            .name,
                    ),
                )
            }
        }
    }
}

/** The call that rings, still ringing here or taken at once. */
fun take(
    context: Context,
    ringing: Ringing,
    answered: Boolean,
): Boolean {
    val graph = context.graph
    val name =
        graph.session
            ?.state
            ?.value
            ?.agent(ringing.agentId)
            ?.name
            .orEmpty()
    val from = From.Ring(ringing.id, answered)
    return LiveCall.start(context, ringing.conversationId, ringing.agentId, name, from, PhoneStanding) {
        graph.callFailed(ringing.conversationId)
    }
}
