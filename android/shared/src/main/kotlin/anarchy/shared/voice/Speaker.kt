// The speaker of a call: it plays what the bot says as it comes, and knows how loud what sounds is.
package anarchy.shared.voice

import android.media.AudioAttributes
import android.media.AudioFormat
import android.media.AudioTrack
import android.os.Build
import java.util.concurrent.ConcurrentLinkedDeque

private const val SPOKEN_RATE = 24_000

/** 50 ms of what is said, so that what is cut stops at once. */
internal const val SLICE = SPOKEN_RATE / 10

internal class Speaker : AutoCloseable {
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
