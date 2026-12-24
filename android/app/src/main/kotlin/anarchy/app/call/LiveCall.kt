// One call with a bot, or the meeting with the team, on this device: the phone and the car have the
// same. The system is told of it, so that it holds it as any call; the sound goes by the link the
// app already has, as that of the watch (shared/voice). A yes said in it is judged by the server, as
// in the call of the web.
package anarchy.app.call

import anarchy.app.Graph
import anarchy.app.graph
import anarchy.shared.contract.CallCommands
import anarchy.shared.state.Session
import anarchy.shared.state.Talk
import anarchy.shared.voice.CallLine
import anarchy.shared.voice.loudness
import android.Manifest
import android.content.Context
import android.content.pm.PackageManager
import android.net.Uri
import android.telecom.DisconnectCause
import androidx.core.telecom.CallAttributesCompat
import androidx.core.telecom.CallControlScope
import androidx.core.telecom.CallEndpointCompat
import androidx.core.telecom.CallsManager
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch

/** Where a call comes from. */
sealed interface From {
    data object New : From

    /** A bot calls. `answered` where the person already said they take it. */
    class Ring(
        val ringId: String,
        val answered: Boolean,
    ) : From

    /** The one that is on another device, brought here. */
    class Elsewhere(
        val callId: String,
        val since: Long,
    ) : From
}

/** How the system is made to hold a call: the phone and the car each have their way. */
interface Standing {
    /** One that rings here and was not answered yet. */
    fun ringing(call: LiveCall) = Unit

    fun up(call: LiveCall)

    fun down(call: LiveCall)
}

/** What a screen of the call reads. */
data class CallView(
    val talk: Talk = Talk(),
    /** When it began, once the server was reached. */
    val since: Long? = null,
    val ringing: Boolean = false,
    /** Set aside by the system, for a call of the operator. */
    val held: Boolean = false,
    /** It sounds by the ear, where the screen is put out when the phone is there. */
    val earpiece: Boolean = false,
    /** The camera is on. */
    val showing: Boolean = false,
    /** The line came back this many times: the other side may have lost what it was shown. */
    val returned: Int = 0,
    val over: Boolean = false,
)

/** One at a time, as the web keeps one in a tab. */
class LiveCall private constructor(
    val context: Context,
    private val graph: Graph,
    private val session: Session,
    val conversationId: String,
    /** The bot that is heard, or who conducts the meeting. */
    val agentId: String,
    val name: String,
    private val from: From,
    private val standing: Standing,
    /** Whether the system takes it for a call by the ear or one that is looked at. */
    private val type: Int,
    /** Told that the call could not be made. */
    private val failed: () -> Unit,
) {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.IO)
    private val over = CompletableDeferred<Unit>()
    private val answered = CompletableDeferred<Unit>()
    private val mutable = MutableStateFlow(CallView(ringing = from is From.Ring && !from.answered))
    val view: StateFlow<CallView> = mutable.asStateFlow()

    private val line =
        CallLine(
            tell = graph::tell,
            over = { over.complete(Unit) },
            heard = ::took,
            playing = { sentence -> mutable.update { it.copy(talk = it.talk.copy(playing = sentence)) } },
            told = { news -> mutable.update { it.copy(talk = it.talk.after(news)) } },
            ears = { graph.ears() },
        )

    /** How loud the microphone is now, from 0 to 1. */
    @Volatile var heard = 0f
        private set

    /** How loud the bot is now. */
    val spoken: Float get() = line.audio.spoken

    init {
        if (from !is From.Ring || from.answered) answered.complete(Unit)
    }

    private suspend fun run() {
        val letGo = graph.hold()
        try {
            val calls = CallsManager(context)
            calls.registerAppWithTelecom(CallsManager.CAPABILITY_BASELINE)
            val ring = from as? From.Ring
            val attributes =
                CallAttributesCompat(
                    name,
                    Uri.fromParts("anarchy", conversationId, null),
                    if (ring == null) CallAttributesCompat.DIRECTION_OUTGOING else CallAttributesCompat.DIRECTION_INCOMING,
                    type,
                )
            calls.addCall(
                attributes,
                onAnswer = { answer() },
                onDisconnect = { hangUp() },
                onSetActive = { hold(false) },
                onSetInactive = { hold(true) },
            ) {
                val work =
                    launch {
                        if (ring != null && !ring.answered) waitForAnswer(ring.ringId)
                        standing.up(this@LiveCall)
                        launch {
                            if (ring == null) setActive() else answer(type)
                            ask()
                        }
                        launch { follow() }
                        launch { line.audio.run() }
                        launch {
                            line.keep(
                                session.state,
                                fell = { mutable.update { it.copy(talk = it.talk.fallen()) } },
                                returned = { mutable.update { it.copy(returned = it.returned + 1) } },
                            )
                        }
                    }
                launch {
                    over.await()
                    // None of them ends by itself, and the system waits for all to let the call go.
                    work.cancel()
                    disconnect(DisconnectCause(DisconnectCause.LOCAL))
                }
            }
        } catch (cancelled: CancellationException) {
            throw cancelled
        } catch (_: Exception) {
            // The system refuses a call while another is being made, among other things.
            failed()
        } finally {
            end()
            letGo()
        }
    }

    /** Rings until the person says, or until the server stops ringing: taken elsewhere, or too late. */
    private suspend fun CoroutineScope.waitForAnswer(ringId: String) {
        standing.ringing(this@LiveCall)
        val gone =
            launch {
                session.state.first { it.phone.ringing?.id != ringId }
                if (!answered.isCompleted) over.complete(Unit)
            }
        answered.await()
        gone.cancel()
    }

    /** What the system says of the call: the button that mutes, and where it sounds. */
    private suspend fun CallControlScope.follow() =
        // A scope of its own: what is launched in that of the call would not stop with the rest, and
        // the system waits for all of it to let the call go.
        coroutineScope {
            launch { isMuted.distinctUntilChanged().collect { if (it != view.value.talk.muted) mute() } }
            launch {
                currentCallEndpoint.collect { at ->
                    mutable.update { it.copy(earpiece = at.type == CallEndpointCompat.TYPE_EARPIECE) }
                }
            }
            // Who shows something is looking at the phone, not holding it to the ear.
            var before: CallEndpointCompat? = null
            view.map { it.showing }.distinctUntilChanged().collect { showing ->
                if (showing) {
                    val now = currentCallEndpoint.first()
                    val loud = availableEndpoints.first().find { it.type == CallEndpointCompat.TYPE_SPEAKER }
                    if (now.type == CallEndpointCompat.TYPE_EARPIECE && loud != null) {
                        before = now
                        requestEndpointChange(loud)
                    }
                } else {
                    before?.let { requestEndpointChange(it) }
                    before = null
                }
            }
        }

    private fun ask() {
        val command =
            when (from) {
                From.New -> CallCommands.start(conversationId, graph.spoken())
                is From.Ring -> CallCommands.answer(from.ringId, graph.spoken())
                is From.Elsewhere -> CallCommands.take(from.callId, graph.spoken())
            }
        val elsewhere = from as? From.Elsewhere
        val refused = {
            failed()
            hangUp()
        }
        line.begin(command, elsewhere?.callId, refused) {
            mutable.update { it.copy(since = elsewhere?.since ?: System.currentTimeMillis()) }
        }
    }

    /** What the microphone takes goes to the server, but not while muted or set aside. */
    private fun took(samples: ByteArray) {
        val level = loudness(samples)
        heard = level
        val now = view.value
        if (now.talk.muted) {
            mutable.update { it.copy(talk = it.talk.took(level)) }
        } else if (!now.held) {
            graph.tell { microphone(samples) }
        }
    }

    private fun end() {
        over.complete(Unit)
        mutable.update { it.copy(over = true, ringing = false, showing = false) }
        line.leave()
        if (graph.call === this) graph.call = null
        standing.down(this)
    }

    /** Takes the call that rings. */
    fun answer() {
        if (answered.complete(Unit)) mutable.update { it.copy(ringing = false) }
    }

    /** Ends it, or says "not now" to one that rings. */
    fun hangUp() {
        val ring = from as? From.Ring
        if (ring != null && !answered.isCompleted) graph.tell { ask(CallCommands.decline(ring.ringId)) }
        over.complete(Unit)
    }

    fun mute() = mutable.update { it.copy(talk = it.talk.mute()) }

    fun hold(on: Boolean) {
        mutable.update { it.copy(held = on) }
        line.audio.aside(on)
    }

    fun show(on: Boolean) {
        if (view.value.showing == on) return
        mutable.update { it.copy(showing = on) }
        if (!on) graph.tell { picture(ByteArray(0)) }
    }

    /** The card of a request is on the screen, so a yes said may answer it. */
    fun cardShown(approvalId: String) = line.cardShown(approvalId)

    companion object {
        /** Whether the call was started: one at a time, and not without the microphone. */
        fun start(
            context: Context,
            conversationId: String,
            agentId: String,
            name: String,
            from: From,
            standing: Standing,
            type: Int = CallAttributesCompat.CALL_TYPE_AUDIO_CALL,
            failed: () -> Unit,
        ): Boolean {
            val app = context.applicationContext
            val graph = app.graph
            val session = graph.session ?: return false
            val ringing = from is From.Ring && !from.answered
            val allowed = app.checkSelfPermission(Manifest.permission.RECORD_AUDIO) == PackageManager.PERMISSION_GRANTED
            // Ringing opens no microphone: that is asked when the person answers.
            if (graph.call != null || !(allowed || ringing)) return false
            val call = LiveCall(app, graph, session, conversationId, agentId, name, from, standing, type, failed)
            graph.call = call
            // What was being heard waits.
            graph.player.pause()
            call.scope.launch { call.run() }
            return true
        }
    }
}
