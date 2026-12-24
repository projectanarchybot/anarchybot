// Where the voice of the person comes from in a call.
package anarchy.shared.voice

import android.annotation.SuppressLint
import android.media.AudioFormat
import android.media.AudioRecord
import android.media.MediaRecorder
import android.media.audiofx.AcousticEchoCanceler
import android.media.audiofx.NoiseSuppressor

/** 50 ms of what is heard, in bytes of 16-bit samples. */
internal const val PIECE = HEARD_RATE / 10

/** The microphone, or what stands for it in a test. */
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
