// The call with a bot, and the meeting with the team, started from the car. The system is told of
// it, so the car shows it and hangs it up as any call; the sound goes by the link the app already
// has. A yes said in it is judged by the server, as in the call of the web.
package anarchy.app.car

import anarchy.app.Graph
import anarchy.app.graph
import anarchy.app.notify.Notices
import anarchy.shared.contract.CallNews
import anarchy.shared.link.LinkState
import anarchy.shared.state.CallListener
import anarchy.shared.state.Session
import anarchy.shared.voice.CallSound
import android.Manifest
import android.content.Context
import android.content.pm.PackageManager
import android.net.Uri
import android.telecom.DisconnectCause
import androidx.core.telecom.CallAttributesCompat
import androidx.core.telecom.CallsManager
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.launch

/** One at a time, as the web keeps one in a tab. */
class CarCall private constructor(
    private val context: Context,
    private val graph: Graph,
    private val session: Session,
    private val conversationId: String,
    private val name: String,
    /** Told that the server did not take the call. */
    private val failed: () -> Unit,
) : CallListener {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.IO)
    private val over = CompletableDeferred<Unit>()
    private var id: String? = null

    @Volatile private var muted = false

    @Volatile private var held = false

    private val audio =
        CallSound(
            silent = { muted || held },
            send = { samples -> graph.tell { microphone(samples) } },
            played = { sentence, done -> graph.tell { id?.let { callPlayed(it, sentence, done) } } },
        )

    private suspend fun run() {
        val letGo = graph.hold()
        try {
            val calls = CallsManager(context)
            calls.registerAppWithTelecom(CallsManager.CAPABILITY_BASELINE)
            val call =
                CallAttributesCompat(
                    name,
                    Uri.fromParts("anarchy", conversationId, null),
                    CallAttributesCompat.DIRECTION_OUTGOING,
                )
            calls.addCall(
                call,
                onAnswer = {},
                onDisconnect = { over.complete(Unit) },
                onSetActive = { held = false },
                onSetInactive = { held = true },
            ) {
                // The system gives the app the standing of a call only while this notice is up.
                Notices.calling(context, graph.words(), name)
                val work =
                    listOf(
                        launch {
                            setActive()
                            ask()
                        },
                        launch { isMuted.collect { muted = it } },
                        launch { audio.run() },
                        launch { comeBack() },
                    )
                launch {
                    over.await()
                    // None of them ends by itself, and the system waits for all to let the call go.
                    work.forEach { it.cancel() }
                    disconnect(DisconnectCause(DisconnectCause.LOCAL))
                }
            }
        } catch (_: Exception) {
            // The system refuses a call while another is being made, among other things.
            failed()
        } finally {
            end()
            letGo()
        }
    }

    private fun ask() =
        graph.tell {
            call = this@CarCall
            callStart(conversationId, graph.spoken()) { made ->
                if (made == null) {
                    failed()
                    over.complete(Unit)
                } else {
                    id = made
                    // Hung up while the server was being reached.
                    if (over.isCompleted) callHangUp(made)
                }
            }
        }

    /** The server keeps a call whose line fell, for whoever asks for it again. */
    private suspend fun comeBack() {
        var fallen = false
        session.state
            .map { it.link == LinkState.Online }
            .distinctUntilChanged()
            .collect { online ->
                if (!online) {
                    fallen = true
                } else if (fallen) {
                    fallen = false
                    graph.tell { id?.let { made -> callBack(made) { error -> if (error != null) over.complete(Unit) } } }
                }
            }
    }

    override fun news(news: CallNews) {
        if (id != null && news.callId != id) return
        // Taken to another device, it is over for this one.
        if (news.news == "ended" || news.news == "moved") over.complete(Unit) else audio.news(news)
    }

    override fun sound(samples: ByteArray) = audio.sound(samples)

    private fun end() {
        over.complete(Unit)
        graph.tell {
            if (call === this@CarCall) call = null
            id?.let { callHangUp(it) }
        }
        Notices.hungUp(context)
        graph.carCall = null
    }

    fun hangUp() {
        over.complete(Unit)
    }

    companion object {
        /** Whether the call was started: not without the microphone and the notice the system asks for. */
        fun start(
            context: Context,
            conversationId: String,
            name: String,
            failed: () -> Unit,
        ): Boolean {
            val app = context.applicationContext
            val graph = app.graph
            val session = graph.session ?: return false
            val allowed = app.checkSelfPermission(Manifest.permission.RECORD_AUDIO) == PackageManager.PERMISSION_GRANTED
            if (graph.carCall != null || !allowed || !Notices.allowed(app)) return false
            val call = CarCall(app, graph, session, conversationId, name, failed)
            graph.carCall = call
            call.scope.launch { call.run() }
            return true
        }
    }
}
