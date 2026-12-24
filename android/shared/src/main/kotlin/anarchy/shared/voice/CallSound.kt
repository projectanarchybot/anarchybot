// The sound of one call: what the microphone takes goes on in short pieces, and what the server says
// plays as it comes, telling which sentence sounds and when all of it did. Nothing of what passes
// here is written anywhere.
package anarchy.shared.voice

import anarchy.shared.contract.CallNews
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.delay
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch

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
    private val ears: () -> Ear,
    /** Every piece the microphone takes: whether it is sent is for who calls to say. */
    private val heard: (ByteArray) -> Unit,
    private val played: (sentence: Int, done: Boolean) -> Unit,
) {
    private val speech = Channel<Out>(Channel.UNLIMITED)

    @Volatile private var speaker: Speaker? = null

    /** How loud the bot is now, from 0 to 1. */
    val spoken: Float get() = speaker?.level() ?: 0f

    /** Until it is cancelled. The microphone was allowed before the call. */
    suspend fun run(): Unit =
        coroutineScope {
            launch(Dispatchers.IO) { listen() }
            launch(Dispatchers.IO) { speak() }
        }

    fun news(news: CallNews) {
        when (news.news) {
            "sentence" -> speech.trySend(Out.Mark(news.number))
            "hush" -> hush()
        }
    }

    fun sound(samples: ByteArray) {
        for (from in samples.indices step SLICE) {
            speech.trySend(Out.Sound(samples.copyOfRange(from, minOf(from + SLICE, samples.size))))
        }
    }

    /** Drops what is queued, which is of an answer that was cut. */
    fun hush() {
        while (speech.tryReceive().isSuccess) continue
        speech.trySend(Out.Hush)
    }

    /** The system set the call aside, or gave it back: what the bot says waits meanwhile. */
    fun aside(on: Boolean) {
        speaker?.pause(on)
    }

    private suspend fun CoroutineScope.listen() {
        ears().use { ear ->
            val piece = ByteArray(PIECE)
            while (isActive) {
                val read = ear.read(piece)
                if (read <= 0) delay(TICK_MS) else heard(piece.copyOf(read))
            }
        }
    }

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
}
