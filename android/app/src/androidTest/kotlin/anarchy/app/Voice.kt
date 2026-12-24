// The voice of the test in place of the one the emulator does not hear. The real microphone is still
// opened and paces it, so that whatever holds it open is seen.
package anarchy.app

import anarchy.shared.voice.Ear
import anarchy.shared.voice.microphone
import android.content.Context
import android.media.AudioManager
import android.media.MediaRecorder
import android.os.SystemClock
import java.util.concurrent.atomic.AtomicInteger

/** A square wave as loud as speech is, or nothing. */
private const val LOUD = 8_000
private const val HALF_WAVE = 20
private const val SAID_MS = 1_000L

object Voice {
    @Volatile private var speaking = false
    private val open = AtomicInteger()

    fun ear(): Ear {
        val real = microphone()
        open.incrementAndGet()
        return object : Ear {
            override fun read(into: ByteArray): Int {
                val read = real.read(into)
                // An emulator with no sound at all gives nothing to pace by.
                val bytes = if (read > 0) read else into.size.also { SystemClock.sleep(50) }
                for (at in 0 until bytes - 1 step 2) {
                    val sample =
                        if (!speaking) {
                            0
                        } else if ((at / 2 / HALF_WAVE) % 2 == 0) {
                            LOUD
                        } else {
                            -LOUD
                        }
                    into[at] = sample.toByte()
                    into[at + 1] = (sample shr 8).toByte()
                }
                return bytes
            }

            override fun close() {
                real.close()
                open.decrementAndGet()
            }
        }
    }

    /** A second of voice, then silence, which the server takes for the end of what was said. */
    fun say() {
        speaking = true
        SystemClock.sleep(SAID_MS)
        speaking = false
    }

    /** Whether anything still holds the microphone for a call: of the app, or as the system sees it. */
    fun held(context: Context) =
        open.get() > 0 ||
            context
                .getSystemService(AudioManager::class.java)
                .activeRecordingConfigurations
                .any { it.clientAudioSource == MediaRecorder.AudioSource.VOICE_COMMUNICATION }
}
