// One call with a bot, or the meeting with the team, on this device: the phone and the car have the
// same. The system is told of it, so that it holds it as any call; the sound goes by the link the
// app already has. A yes said in it is judged by the server, as in the call of the web.
package anarchy.app.call

import anarchy.app.Graph
import anarchy.app.graph
import anarchy.shared.contract.CallCommands
import anarchy.shared.contract.CallNews
import anarchy.shared.contract.Command
import anarchy.shared.link.LinkState
import anarchy.shared.state.CallListener
import anarchy.shared.state.Session
import anarchy.shared.state.Talk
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
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import kotlinx.serialization.json.JsonPrimitive

/** A call whose line does not come back in this long is over, as in the web and in the server. */
private const val LONGEST_FALL_MS = 2 * 60_000L
private const val TICK_MS = 50L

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

/** What goes to the speaker, in the order the server sent it. */
private sealed interface Out {
    class Mark(
        val sentence: Int,
    ) : Out

    class Sound(
        val samples: ByteArray,
    ) : Out

    data object Hush : Out
}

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
) : CallListener {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.IO)
    private val over = CompletableDeferred<Unit>()
    private val answered = CompletableDeferred<Unit>()
    private val speech = Channel<Out>(Channel.UNLIMITED)
    private val mutable = MutableStateFlow(CallView(ringing = from is From.Ring && !from.answered))
    val view: StateFlow<CallView> = mutable.asStateFlow()

    @Volatile private var id: String? = null

    /** The server ended it or it went to another device, so there is nothing to hang up. */
    @Volatile private var closed = false

    @Volatile private var speaker: Speaker? = null

    /** How loud the microphone is now, from 0 to 1. */
    @Volatile var heard = 0f
        private set

    /** How loud the bot is now. */
    val spoken: Float get() = speaker?.level() ?: 0f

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
                        launch(Dispatchers.IO) { listen() }
                        launch(Dispatchers.IO) { speak() }
                        launch { comeBack() }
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

    private fun ask() =
        graph.tell {
            call = this@LiveCall
            if (from is From.Elsewhere) id = from.callId
            order(taking()) { reply ->
                val made =
                    when {
                        reply.error != null -> null
                        from is From.Elsewhere -> from.callId
                        else -> (reply.body["callId"] as? JsonPrimitive)?.content
                    }
                if (made == null) {
                    closed = true
                    failed()
                    over.complete(Unit)
                } else {
                    id = made
                    val since = (from as? From.Elsewhere)?.since ?: System.currentTimeMillis()
                    mutable.update { it.copy(since = since) }
                    // Hung up while the server was being reached.
                    if (over.isCompleted) order(CallCommands.hangUp(made))
                }
            }
        }

    private fun taking(): Command =
        when (from) {
            From.New -> CallCommands.start(conversationId, graph.spoken())
            is From.Ring -> CallCommands.answer(from.ringId, graph.spoken())
            is From.Elsewhere -> CallCommands.take(from.callId, graph.spoken())
        }

    /** The server keeps a call whose line fell, for whoever asks for it again, for a while. */
    private suspend fun CoroutineScope.comeBack() {
        var fallen: Job? = null
        session.state.map { it.link }.distinctUntilChanged().collect { link ->
            when (link) {
                LinkState.Online -> {
                    fallen?.let {
                        it.cancel()
                        fallen = null
                        back()
                    }
                }

                LinkState.SignedOut -> {
                    over.complete(Unit)
                }

                else -> {
                    if (fallen == null) {
                        mutable.update { it.copy(talk = it.talk.fallen()) }
                        hush()
                        fallen =
                            launch {
                                delay(LONGEST_FALL_MS)
                                over.complete(Unit)
                            }
                    }
                }
            }
        }
    }

    private fun back() =
        graph.tell {
            id?.let { made ->
                order(CallCommands.back(made)) { reply ->
                    if (reply.error != null) {
                        closed = true
                        over.complete(Unit)
                    } else {
                        mutable.update { it.copy(returned = it.returned + 1) }
                    }
                }
            }
        }

    private suspend fun CoroutineScope.listen() {
        graph.ears().use { ear ->
            val piece = ByteArray(PIECE)
            while (isActive) {
                val read = ear.read(piece)
                if (read <= 0) {
                    delay(TICK_MS)
                    continue
                }
                val level = loudness(piece, read)
                heard = level
                val now = view.value
                if (now.talk.muted) {
                    mutable.update { it.copy(talk = it.talk.took(level)) }
                } else if (!now.held) {
                    val samples = piece.copyOf(read)
                    graph.tell { microphone(samples) }
                }
            }
        }
    }

    /** Plays as it comes, telling the server which sentence sounds and when it is done. */
    private suspend fun speak() {
        val out = Speaker()
        speaker = out
        try {
            var sentence = 0
            var next = speech.receive()
            while (true) {
                when (val now = next) {
                    is Out.Mark -> {
                        sentence = now.sentence
                        mutable.update { it.copy(talk = it.talk.copy(playing = now.sentence)) }
                        played(sentence, false)
                    }

                    is Out.Sound -> {
                        out.write(now.samples)
                    }

                    Out.Hush -> {
                        out.flush()
                    }
                }
                next = speech.tryReceive().getOrNull() ?: run {
                    out.push()
                    while (!out.drained) delay(TICK_MS)
                    if (sentence != 0) played(sentence, true)
                    speech.receive()
                }
            }
        } finally {
            speaker = null
            out.close()
        }
    }

    private fun played(
        sentence: Int,
        done: Boolean,
    ) = graph.tell { id?.let { order(CallCommands.played(it, sentence, done)) } }

    /** Drops what is queued, which is of an answer that was cut. */
    private fun hush() {
        while (speech.tryReceive().isSuccess) continue
        speech.trySend(Out.Hush)
    }

    override fun news(news: CallNews) {
        if (id != null && news.callId != id) return
        mutable.update { it.copy(talk = it.talk.after(news)) }
        when (news.news) {
            "sentence" -> {
                speech.trySend(Out.Mark(news.number))
            }

            "hush" -> {
                hush()
            }

            // Taken to another device, it is over for this one.
            "ended", "moved" -> {
                closed = true
                over.complete(Unit)
            }
        }
    }

    override fun sound(samples: ByteArray) {
        for (from in samples.indices step SLICE) {
            speech.trySend(Out.Sound(samples.copyOfRange(from, minOf(from + SLICE, samples.size))))
        }
    }

    private fun end() {
        over.complete(Unit)
        mutable.update { it.copy(over = true, ringing = false, showing = false) }
        graph.tell {
            if (call === this@LiveCall) call = null
            id?.takeUnless { closed }?.let { order(CallCommands.hangUp(it)) }
        }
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
        if (ring != null && !answered.isCompleted) graph.tell { order(CallCommands.decline(ring.ringId)) }
        over.complete(Unit)
    }

    fun mute() = mutable.update { it.copy(talk = it.talk.mute()) }

    fun hold(on: Boolean) {
        mutable.update { it.copy(held = on) }
        speaker?.pause(on)
    }

    fun show(on: Boolean) {
        if (view.value.showing == on) return
        mutable.update { it.copy(showing = on) }
        if (!on) graph.tell { picture(ByteArray(0)) }
    }

    /** The card of a request is on the screen, so a yes said may answer it. */
    fun cardShown(approvalId: String) = graph.tell { id?.let { order(CallCommands.cardShown(it, approvalId)) } }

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
            call.scope.launch { call.run() }
            return true
        }
    }
}
