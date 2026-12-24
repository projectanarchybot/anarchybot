// A button of a widget, or "Parar" on the notice of the work that goes on.
package anarchy.app.widgets

import anarchy.app.graph
import anarchy.shared.contract.Wire
import anarchy.shared.glance.Act
import anarchy.shared.glance.Pending
import android.app.KeyguardManager
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import kotlinx.coroutines.launch
import kotlinx.coroutines.withTimeoutOrNull

/** A receiver has some ten seconds. */
private const val PATIENCE_MS = 8_000L
private const val SERVER = "server"
private const val PERSON = "person"
private const val ACT = "act"
private const val STOP = "stop"
private const val HEAR = "hear"
private const val PIECE = "piece"
private const val CONVERSATION = "conversation"
private const val AGENT = "agent"

/** Not exported: only what the app itself put on the screen reaches it. */
class ActionReceiver : BroadcastReceiver() {
    override fun onReceive(
        context: Context,
        intent: Intent,
    ) {
        val graph = context.graph
        val session = graph.session ?: return
        // An act is of one server and one person: after leaving, or entering another, it says nothing.
        if (intent.getStringExtra(SERVER) != session.server.origin) return
        if (intent.getStringExtra(PERSON) != session.state.value.me) return
        if (context.getSystemService(KeyguardManager::class.java).isDeviceLocked) return

        if (intent.action == STOP) {
            val conversation = intent.getStringExtra(CONVERSATION) ?: return
            val agent = intent.getStringExtra(AGENT) ?: return
            val letGo = graph.hold()
            val done = goAsync()
            graph.scope.launch {
                session.stop(conversation, agent)
                letGo()
                done.finish()
            }
            return
        }
        if (intent.action == HEAR) {
            val piece = intent.getStringExtra(PIECE) ?: return
            val done = goAsync()
            graph.scope.launch {
                hear(context, piece)
                done.finish()
            }
            return
        }
        val act =
            intent.getStringExtra(ACT)?.let { runCatching { Wire.decodeFromString(Act.serializer(), it) }.getOrNull() }
                ?: return
        graph.shelf.press(Pending(session.server.origin, session.state.value.me, act, System.currentTimeMillis()))
        // Kept for later too, for a press without network.
        Looks.soon(context)
        val done = goAsync()
        graph.scope.launch {
            // What was pressed shows before the server answers.
            redraw(context)
            withTimeoutOrNull(PATIENCE_MS) { Looks.now(context) }
            done.finish()
        }
    }

    companion object {
        private fun of(
            context: Context,
            server: String,
            person: String,
        ) = Intent(context, ActionReceiver::class.java).putExtra(SERVER, server).putExtra(PERSON, person)

        fun intent(
            context: Context,
            server: String,
            person: String,
            act: Act,
        ): Intent = of(context, server, person).putExtra(ACT, Wire.encodeToString(Act.serializer(), act))

        fun hear(
            context: Context,
            server: String,
            person: String,
            piece: String,
        ): Intent = of(context, server, person).setAction(HEAR).putExtra(PIECE, piece)

        fun stop(
            context: Context,
            server: String,
            person: String,
            conversationId: String,
            agentId: String,
        ): Intent =
            of(context, server, person)
                .setAction(STOP)
                .putExtra(CONVERSATION, conversationId)
                .putExtra(AGENT, agentId)
    }
}
