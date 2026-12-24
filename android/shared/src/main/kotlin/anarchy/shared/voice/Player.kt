// Plays 16-bit samples as they arrive. One thing sounds at a time (web/src/voice/player.svelte.ts).
package anarchy.shared.voice

import android.media.AudioAttributes
import android.media.AudioFormat
import android.media.AudioTrack
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import okhttp3.Call
import java.io.IOException
import java.io.InputStream
import kotlin.concurrent.thread

private const val CHUNK = 8_192
private const val TICK_MS = 100L
private const val SECOND_MS = 1_000L

class Player {
    /** What sounds now: the id of a message or of a recording. */
    var key by mutableStateOf<String?>(null)
        private set
    var paused by mutableStateOf(false)
        private set
    var elapsed by mutableLongStateOf(0)
        private set

    /** The key of the last that could not be played. */
    var failed by mutableStateOf<String?>(null)
        private set

    private var call: Call? = null

    /** Starts it, or pauses and goes on with it. `skip` bytes of a header are not sound. */
    @Synchronized
    fun toggle(
        of: String,
        rate: Int,
        skip: Int,
        fetch: () -> Call,
    ) {
        if (key == of) {
            paused = !paused
            return
        }
        stop()
        val mine = fetch()
        call = mine
        key = of
        paused = false
        elapsed = 0
        failed = null
        thread {
            try {
                mine.execute().use { reply ->
                    if (!reply.isSuccessful) throw IOException("refused")
                    play(mine, reply.body.byteStream(), rate, skip)
                }
                done(mine, null)
            } catch (_: IOException) {
                done(mine, of)
            }
        }
    }

    /** Keeps what sounds where it is, for something else that is now to be heard. */
    @Synchronized
    fun pause() {
        if (key != null) paused = true
    }

    @Synchronized
    fun stop() {
        call?.cancel()
        call = null
        key = null
    }

    /** What was given up says nothing: something else may be sounding by now. */
    @Synchronized
    private fun done(
        mine: Call,
        unplayed: String?,
    ) {
        if (call !== mine) return
        stop()
        failed = unplayed
    }

    private fun play(
        mine: Call,
        sound: InputStream,
        rate: Int,
        skip: Int,
    ) {
        val format =
            AudioFormat
                .Builder()
                .setSampleRate(rate)
                .setEncoding(AudioFormat.ENCODING_PCM_16BIT)
                .setChannelMask(AudioFormat.CHANNEL_OUT_MONO)
                .build()
        val speech =
            AudioAttributes
                .Builder()
                .setUsage(AudioAttributes.USAGE_MEDIA)
                .setContentType(AudioAttributes.CONTENT_TYPE_SPEECH)
                .build()
        val track =
            AudioTrack
                .Builder()
                .setAudioAttributes(speech)
                .setAudioFormat(format)
                .build()

        fun heard() {
            elapsed = track.playbackHeadPosition * SECOND_MS / rate
        }

        /** Holds here while paused. False once it was given up. */
        fun goingOn(): Boolean {
            while (paused && !mine.isCanceled()) {
                track.pause()
                Thread.sleep(TICK_MS)
            }
            if (!mine.isCanceled()) track.play()
            return !mine.isCanceled()
        }
        try {
            sound.skip(skip.toLong())
            val chunk = ByteArray(CHUNK)
            var held = 0
            var frames = 0L
            while (goingOn()) {
                val read = sound.read(chunk, held, chunk.size - held)
                if (read < 0) break
                held += read
                // A sample is two bytes: half of one waits for the rest of it.
                val whole = held - held % 2
                var written = 0
                while (written < whole && goingOn()) {
                    written += track.write(chunk, written, whole - written, AudioTrack.WRITE_NON_BLOCKING).coerceAtLeast(0)
                    heard()
                    if (written < whole) Thread.sleep(TICK_MS)
                }
                frames += whole / 2
                if (held > whole) chunk[0] = chunk[whole]
                held -= whole
            }
            while (goingOn() && track.playbackHeadPosition < frames) {
                heard()
                Thread.sleep(TICK_MS)
            }
        } finally {
            track.release()
        }
    }
}
