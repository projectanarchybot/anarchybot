// What the microphone hears, as the WAV the server takes: one channel, 16 bits.
package anarchy.shared.voice

import android.annotation.SuppressLint
import android.media.AudioFormat
import android.media.AudioRecord
import android.media.MediaRecorder
import java.io.ByteArrayOutputStream
import java.nio.ByteBuffer
import java.nio.ByteOrder
import kotlin.concurrent.thread
import kotlin.math.sqrt

/** The rate of what is heard, and of what was kept of it. */
const val HEARD_RATE = 16_000
const val WAV_HEADER = 44

/** A tenth of a second of sound. */
private const val CHUNK = HEARD_RATE / 10 * 2
private const val LOUDEST = 32_768f
private const val GAIN = 4f

/** `samples` with the header of a WAV file in front. */
private fun wav(samples: ByteArray): ByteArray {
    val whole = ByteBuffer.allocate(WAV_HEADER + samples.size).order(ByteOrder.LITTLE_ENDIAN)
    whole.put("RIFF".toByteArray()).putInt(WAV_HEADER - 8 + samples.size).put("WAVEfmt ".toByteArray())
    // Samples as they are, one channel.
    whole.putInt(16).putShort(1).putShort(1)
    whole
        .putInt(HEARD_RATE)
        .putInt(HEARD_RATE * 2)
        .putShort(2)
        .putShort(16)
    whole.put("data".toByteArray()).putInt(samples.size).put(samples)
    return whole.array()
}

/** How loud 16-bit samples are, from 0 to 1, as the web measures it. */
fun loudness(
    chunk: ByteArray,
    length: Int = chunk.size,
): Float {
    val samples = ByteBuffer.wrap(chunk, 0, length).order(ByteOrder.LITTLE_ENDIAN).asShortBuffer()
    var power = 0f
    val count = samples.remaining()
    while (samples.hasRemaining()) {
        val one = samples.get() / LOUDEST
        power += one * one
    }
    return if (count == 0) 0f else (sqrt(power / count) * GAIN).coerceAtMost(1f)
}

class Capture private constructor(
    private val record: AudioRecord,
) {
    private val heard = ByteArrayOutputStream()

    /** How loud it is now, from 0 to 1. */
    @Volatile
    var level = 0f
        private set

    @Volatile
    private var on = true

    private val reading =
        thread {
            val chunk = ByteArray(CHUNK)
            while (on) {
                val length = record.read(chunk, 0, chunk.size)
                if (length <= 0) break
                heard.write(chunk, 0, length)
                level = loudness(chunk, length)
            }
        }

    /** Nothing when it was stopped before anything was recorded. */
    fun stop(): ByteArray? {
        end()
        return heard.toByteArray().takeIf { it.isNotEmpty() }?.let(::wav)
    }

    fun cancel() = end()

    private fun end() {
        if (!on) return
        on = false
        reading.join()
        record.stop()
        record.release()
    }

    companion object {
        /** Nothing when the microphone cannot be had. Only called once the person allowed it. */
        @SuppressLint("MissingPermission")
        fun open(): Capture? {
            val least = AudioRecord.getMinBufferSize(HEARD_RATE, AudioFormat.CHANNEL_IN_MONO, AudioFormat.ENCODING_PCM_16BIT)
            if (least <= 0) return null
            val record =
                AudioRecord(
                    MediaRecorder.AudioSource.MIC,
                    HEARD_RATE,
                    AudioFormat.CHANNEL_IN_MONO,
                    AudioFormat.ENCODING_PCM_16BIT,
                    maxOf(least, CHUNK * 4),
                )
            if (record.state == AudioRecord.STATE_INITIALIZED) record.startRecording()
            if (record.recordingState == AudioRecord.RECORDSTATE_RECORDING) return Capture(record)
            record.release()
            return null
        }
    }
}
