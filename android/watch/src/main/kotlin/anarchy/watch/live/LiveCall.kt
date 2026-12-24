// The call with a bot, or the meeting with the team, on the watch. The sound goes by the link the
// app already has, as that of the car does.
package anarchy.watch.live

import anarchy.shared.contract.CallNews
import anarchy.shared.state.CallListener
import anarchy.shared.voice.CallSound
import anarchy.watch.Graph
import anarchy.watch.record.Listening
import android.content.Context
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.launch

/** One at a time. It goes on while the screen changes, until hung up by either side. */
class LiveCall(
    private val context: Context,
    private val graph: Graph,
    val conversationId: String,
) : CallListener {
    private val letGo = graph.hold()
    private var id: String? = null
    private var over = false
    private var sound: Job? = null

    var muted by mutableStateOf(false)

    /** Since when the server took it. */
    var since by mutableStateOf<Long?>(null)
        private set

    private val audio =
        CallSound(
            silent = { muted },
            send = { samples -> graph.tell { microphone(samples) } },
            played = { sentence, done -> graph.tell { id?.let { callPlayed(it, sentence, done) } } },
        )

    fun start() {
        Listening.start(context)
        sound = CoroutineScope(SupervisorJob() + Dispatchers.IO).launch { audio.run() }
        graph.tell {
            call = this@LiveCall
            callStart(conversationId, graph.spoken()) { made ->
                if (made == null) {
                    hangUp()
                } else {
                    id = made
                    since = System.currentTimeMillis()
                    // Hung up while the server was being reached.
                    if (over) callHangUp(made)
                }
            }
        }
    }

    override fun news(news: CallNews) {
        if (id != null && news.callId != id) return
        // Taken to another device, it is over for this one.
        if (news.news == "ended" || news.news == "moved") hangUp() else audio.news(news)
    }

    override fun sound(samples: ByteArray) = audio.sound(samples)

    fun hangUp() {
        if (over) return
        over = true
        sound?.cancel()
        graph.tell {
            if (call === this@LiveCall) call = null
            id?.let { callHangUp(it) }
        }
        Listening.stop(context)
        graph.live = null
        letGo()
    }
}
