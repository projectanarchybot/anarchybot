// One call as the server holds it, seen from this device: how it is asked for and let go, what is
// told of its sound and how it outlives a fall of the link. The phone, the car and the watch each
// hold it before their system in their own way.
package anarchy.shared.voice

import anarchy.shared.contract.CallCommands
import anarchy.shared.contract.CallNews
import anarchy.shared.contract.Command
import anarchy.shared.link.LinkState
import anarchy.shared.state.CallListener
import anarchy.shared.state.Session
import anarchy.shared.state.TeamState
import kotlinx.coroutines.Job
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.launch
import kotlinx.serialization.json.JsonPrimitive

/** A call whose line does not come back in this long is over, as in the web and in the server. */
private const val LONGEST_FALL_MS = 2 * 60_000L

class CallLine(
    /** Does something with the session, in its thread. */
    private val tell: (Session.() -> Unit) -> Unit,
    /** Nothing more is to be done here: ended, taken to another device or given up. */
    private val over: () -> Unit,
    heard: (ByteArray) -> Unit,
    /** A sentence began to sound. */
    playing: (sentence: Int) -> Unit = {},
    /** What the server says of this call, before it is acted on. */
    private val told: (CallNews) -> Unit = {},
    ears: () -> Ear = ::microphone,
) : CallListener {
    val audio =
        CallSound(ears, heard) { sentence, done ->
            if (!done) playing(sentence)
            tell { id?.let { order(CallCommands.played(it, sentence, done)) } }
        }

    @Volatile private var id: String? = null

    /** The server ended it or it went to another device, so there is nothing to hang up. */
    @Volatile private var closed = false

    /** Let go of here, maybe before the server had answered. */
    private var left = false

    /**
     * Asks for the call by `command`, which makes it or, where it is `known`, takes one that already
     * is. `made` runs once the server holds it here.
     */
    fun ask(
        command: Command,
        known: String? = null,
        refused: () -> Unit,
        made: () -> Unit,
    ) = tell {
        call = this@CallLine
        id = known
        order(command) { reply ->
            val taken = if (reply.error != null) null else known ?: (reply.body["callId"] as? JsonPrimitive)?.content
            if (taken == null) {
                closed = true
                refused()
            } else {
                id = taken
                made()
                // Hung up while the server was being reached.
                if (left) order(CallCommands.hangUp(taken))
            }
        }
    }

    /**
     * The server keeps a call whose line fell, for whoever asks for it again, for a while. Runs
     * until cancelled.
     */
    suspend fun keep(
        states: Flow<TeamState>,
        fell: () -> Unit = {},
        returned: () -> Unit = {},
    ): Unit =
        coroutineScope {
            var fallen: Job? = null
            states.map { it.link }.distinctUntilChanged().collect { link ->
                when (link) {
                    LinkState.Online -> {
                        fallen?.let {
                            it.cancel()
                            fallen = null
                            back(returned)
                        }
                    }

                    LinkState.SignedOut -> {
                        over()
                    }

                    else -> {
                        if (fallen == null) {
                            fell()
                            audio.hush()
                            fallen =
                                launch {
                                    delay(LONGEST_FALL_MS)
                                    over()
                                }
                        }
                    }
                }
            }
        }

    private fun back(returned: () -> Unit) =
        tell {
            id?.let { made ->
                order(CallCommands.back(made)) { reply ->
                    if (reply.error != null) {
                        closed = true
                        over()
                    } else {
                        returned()
                    }
                }
            }
        }

    override fun news(news: CallNews) {
        if (id != null && news.callId != id) return
        told(news)
        // Taken to another device, it is over for this one, and goes on for the other.
        if (news.news == "ended" || news.news == "moved") {
            closed = true
            over()
        } else {
            audio.news(news)
        }
    }

    override fun sound(samples: ByteArray) = audio.sound(samples)

    /** The card of a request is on the screen, so a yes said may answer it. */
    fun cardShown(approvalId: String) = tell { id?.let { order(CallCommands.cardShown(it, approvalId)) } }

    /** Lets it go: the server is told, unless it was the server that ended it. */
    fun leave() =
        tell {
            if (call === this@CallLine) call = null
            left = true
            if (!closed) id?.let { order(CallCommands.hangUp(it)) }
        }
}
