// The sound of one call: what the microphone takes goes to the server in short pieces, and what the
// server says plays as it comes, telling it which sentence sounds and when all of it did. The phone
// in a car and the watch call by it.
package anarchy.shared.voice

import anarchy.shared.contract.CallNews
import android.annotation.SuppressLint
import android.media.AudioAttributes
import android.media.AudioFormat
import android.media.AudioRecord
import android.media.AudioTrack
import android.media.MediaRecorder
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.delay
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch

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

class CallSound(
    /** Whether nothing is to be sent now. */
    private val silent: () -> Boolean,
    private val send: (ByteArray) -> Unit,
    private val played: (sentence: Int, done: Boolean) -> Unit,
) {
    private val speech = Channel<Out>(Channel.UNLIMITED)

    /** Until it is cancelled. The microphone was allowed before the call. */
    suspend fun run(): Unit =
        coroutineScope {
            launch(Dispatchers.IO) { listen() }
            launch(Dispatchers.IO) { speak() }
        }

    fun news(news: CallNews) {
        when (news.news) {
            "sentence" -> {
                speech.trySend(Out.Mark(news.number))
            }

            "hush" -> {
                // What is queued is of the answer that was cut.
                while (speech.tryReceive().isSuccess) continue
                speech.trySend(Out.Hush)
            }
        }
    }

    fun sound(samples: ByteArray) {
        speech.trySend(Out.Sound(samples))
    }

    @SuppressLint("MissingPermission")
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
                } else if (!silent()) {
                    send(piece.copyOf(read))
                }
            }
        } finally {
            microphone.release()
        }
    }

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
}
