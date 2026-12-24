// The microphone and the speaker of a call. Nothing of what passes here is written anywhere.
package anarchy.app.call

import android.annotation.SuppressLint
import android.media.AudioAttributes
import android.media.AudioFormat
import android.media.AudioRecord
import android.media.AudioTrack
import android.media.MediaRecorder
import android.media.audiofx.AcousticEchoCanceler
import android.media.audiofx.NoiseSuppressor
import android.os.Build
import java.util.concurrent.ConcurrentLinkedDeque
import kotlin.math.min
import kotlin.math.sqrt

private const val HEARD_RATE = 16_000
private const val SPOKEN_RATE = 24_000

/** 50 ms of what is heard, in bytes of 16-bit samples. */
const val PIECE = HEARD_RATE / 10

/** 50 ms of what is said, so that what is cut stops at once. */
const val SLICE = SPOKEN_RATE / 10

/** How loud 16-bit samples are, from 0 to 1, as the web measures it. */
fun loudness(
    samples: ByteArray,
    bytes: Int = samples.size,
): Float {
    var sum = 0.0
    for (at in 0 until bytes - 1 step 2) {
        val sample = ((samples[at].toInt() and 0xff) or (samples[at + 1].toInt() shl 8)) / 32_768.0
        sum += sample * sample
    }
    return if (bytes < 2) 0f else min(1.0, sqrt(sum / (bytes / 2)) * 4).toFloat()
}

/** Where the voice of the person comes from. */
interface Ear : AutoCloseable {
    /** Waits for what is heard, and says how many bytes of it came. */
    fun read(into: ByteArray): Int
}

/** The microphone, with the cancelling of echo and of noise of the system. Who calls asked for it. */
@SuppressLint("MissingPermission")
fun microphone(): Ear {
    val least = AudioRecord.getMinBufferSize(HEARD_RATE, AudioFormat.CHANNEL_IN_MONO, AudioFormat.ENCODING_PCM_16BIT)
    val record =
        AudioRecord(
            MediaRecorder.AudioSource.VOICE_COMMUNICATION,
            HEARD_RATE,
            AudioFormat.CHANNEL_IN_MONO,
            AudioFormat.ENCODING_PCM_16BIT,
            maxOf(least, PIECE * 2),
        )
    val effects =
        listOfNotNull(
            if (AcousticEchoCanceler.isAvailable()) AcousticEchoCanceler.create(record.audioSessionId) else null,
            if (NoiseSuppressor.isAvailable()) NoiseSuppressor.create(record.audioSessionId) else null,
        )
    effects.forEach { it.enabled = true }
    record.startRecording()
    return object : Ear {
        override fun read(into: ByteArray) = record.read(into, 0, into.size)

        override fun close() {
            effects.forEach { it.release() }
            record.release()
        }
    }
}

/** Plays what the bot says as it comes, and knows how loud what sounds now is. */
class Speaker : AutoCloseable {
    private val track =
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

    /** Samples written since the last flush, and where each piece of them ends with how loud it is. */
    private var written = 0
    private val marks = ConcurrentLinkedDeque<Pair<Int, Float>>()

    init {
        // Left to itself, the system waits for its buffer to be full, and a short sentence never sounds.
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) track.setStartThresholdInFrames(1)
        track.play()
    }

    fun write(samples: ByteArray) {
        written += maxOf(track.write(samples, 0, samples.size), 0) / 2
        marks.add(written to loudness(samples))
    }

    /** Nothing more is coming for now: before Android 12, only silence can fill the buffer and start it. */
    fun push() {
        val missing = track.bufferSizeInFrames - written
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.S && written > 0 && missing > 0) write(ByteArray(missing * 2))
    }

    /** All that was written has been played. */
    val drained get() = track.playbackHeadPosition >= written

    fun level(): Float {
        val head = track.playbackHeadPosition
        while ((marks.peekFirst()?.first ?: Int.MAX_VALUE) <= head) marks.pollFirst()
        return marks.peekFirst()?.second ?: 0f
    }

    fun flush() {
        track.pause()
        track.flush()
        track.play()
        written = 0
        marks.clear()
    }

    /** Stops where it is, to go on from there. */
    fun pause(on: Boolean) = if (on) track.pause() else track.play()

    override fun close() {
        marks.clear()
        track.release()
    }
}
