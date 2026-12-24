// The call with a bot, or the meeting with the team, on the watch. The sound goes by the link the
// app already has, as that of the phone does (shared/voice).
package anarchy.watch.live

import anarchy.shared.contract.CallCommands
import anarchy.shared.voice.CallLine
import anarchy.watch.Graph
import anarchy.watch.record.Listening
import android.content.Context
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.launch

/** One at a time. It goes on while the screen changes, until hung up by either side. */
class LiveCall(
    private val context: Context,
    private val graph: Graph,
    val conversationId: String,
    /** The ring this takes, when the bot is the one who called. */
    private val ring: String? = null,
) {
    private val letGo = graph.hold()
    private var over = false
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.IO)

    var muted by mutableStateOf(false)

    /** Since when the server took it. */
    var since by mutableStateOf<Long?>(null)
        private set

    private val line =
        CallLine(
            tell = graph::tell,
            over = ::hangUp,
            heard = { samples -> if (!muted) graph.tell { microphone(samples) } },
        )

    fun start() {
        Listening.start(context)
        // What was being heard waits.
        graph.player.pause()
        scope.launch { line.audio.run() }
        graph.session?.let { session -> scope.launch { line.keep(session.state) } }
        val command =
            ring?.let { CallCommands.answer(it, graph.spoken()) } ?: CallCommands.start(conversationId, graph.spoken())
        val refused = {
            graph.refused = conversationId
            hangUp()
        }
        line.begin(command, refused = refused) {
            since = System.currentTimeMillis()
        }
    }

    fun hangUp() {
        if (over) return
        over = true
        scope.cancel()
        line.leave()
        Listening.stop(context)
        graph.live = null
        letGo()
    }
}
