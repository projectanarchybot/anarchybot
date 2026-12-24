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
import android.Manifest
import android.annotation.SuppressLint
import android.content.Context
import android.content.pm.PackageManager
import android.media.AudioAttributes
import android.media.AudioFormat
import android.media.AudioRecord
import android.media.AudioTrack
import android.media.MediaRecorder
import android.net.Uri
import android.telecom.DisconnectCause
import androidx.core.telecom.CallAttributesCompat
import androidx.core.telecom.CallsManager
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch

private const val HEARD_RATE = 16_000
private const val SPOKEN_RATE = 24_000

/** 50 ms of what is heard, in bytes of 16-bit samples. */
private const val PIECE = HEARD_RATE / 10
private const val TICK_MS = 50L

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
    private val speech = Channel<Out>(Channel.UNLIMITED)
    private var id: String? = null

    @Volatile private var muted = false

    @Volatile private var held = false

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
                        launch(Dispatchers.IO) { listen() },
                        launch(Dispatchers.IO) { speak() },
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

    @SuppressLint("MissingPermission") // Asked in `start`, before the call is made.
    private suspend fun CoroutineScope.listen() {
        val least = AudioRecord.getMinBufferSize(HEARD_RATE, AudioFormat.CHANNEL_IN_MONO, AudioFormat.ENCODING_PCM_16BIT)
        val microphone =
            AudioRecord(
                MediaRecorder.AudioSource.VOICE_COMMUNICATION,
                HEARD_RATE,
                AudioFormat.CHANNEL_IN_MONO,
                AudioFormat.ENCODING_PCM_16BIT,
                maxOf(least, PIECE * 2),
            )
        try {
            microphone.startRecording()
            val piece = ByteArray(PIECE)
            while (isActive) {
                val read = microphone.read(piece, 0, piece.size)
                if (read <= 0) {
                    delay(TICK_MS)
                } else if (!muted && !held) {
                    val samples = piece.copyOf(read)
                    graph.tell { microphone(samples) }
                }
            }
        } finally {
            microphone.release()
        }
    }

    /** Plays as it comes, telling the server which sentence sounds and when it is done. */
    private suspend fun speak() {
        val speaker =
            AudioTrack
                .Builder()
                .setAudioAttributes(
                    AudioAttributes
                        .Builder()
                        .setUsage(AudioAttributes.USAGE_VOICE_COMMUNICATION)
                        .setContentType(AudioAttributes.CONTENT_TYPE_SPEECH)
                        .build(),
                ).setAudioFormat(
                    AudioFormat
                        .Builder()
                        .setSampleRate(SPOKEN_RATE)
                        .setChannelMask(AudioFormat.CHANNEL_OUT_MONO)
                        .setEncoding(AudioFormat.ENCODING_PCM_16BIT)
                        .build(),
                ).build()
        try {
            speaker.play()
            var sentence = 0
            var written = 0
            var next = speech.receive()
            while (true) {
                when (val out = next) {
                    is Out.Mark -> {
                        sentence = out.sentence
                        played(sentence, false)
                    }

                    is Out.Sound -> {
                        written += maxOf(speaker.write(out.samples, 0, out.samples.size), 0) / 2
                    }

                    Out.Hush -> {
                        speaker.pause()
                        speaker.flush()
                        speaker.play()
                        written = 0
                    }
                }
                next = speech.tryReceive().getOrNull() ?: run {
                    while (speaker.playbackHeadPosition < written) delay(TICK_MS)
                    if (sentence != 0) played(sentence, true)
                    speech.receive()
                }
            }
        } finally {
            speaker.release()
        }
    }

    private fun played(
        sentence: Int,
        done: Boolean,
    ) = graph.tell { id?.let { callPlayed(it, sentence, done) } }

    override fun news(news: CallNews) {
        if (id != null && news.callId != id) return
        when (news.news) {
            "sentence" -> {
                speech.trySend(Out.Mark(news.number))
            }

            "hush" -> {
                // What is queued is of the answer that was cut.
                while (speech.tryReceive().isSuccess) continue
                speech.trySend(Out.Hush)
            }

            // Taken to another device, it is over for this one.
            "ended", "moved" -> {
                over.complete(Unit)
            }
        }
    }

    override fun sound(samples: ByteArray) {
        speech.trySend(Out.Sound(samples))
    }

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
