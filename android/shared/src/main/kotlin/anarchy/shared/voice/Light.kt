// What goes to the server to be heard, made light where the device can: Opus in an Ogg file.
// The watch, whose oldest system is newer, is checked with this file too.
@file:SuppressLint("ObsoleteSdkInt")

package anarchy.shared.voice

import android.annotation.SuppressLint
import android.media.MediaCodec
import android.media.MediaFormat
import android.media.MediaMuxer
import android.os.Build
import androidx.annotation.RequiresApi
import java.io.File

/** Bits a second, as the web's: the same words as from the WAV. */
private const val BIT_RATE = 12_000

/** Silence after what was said: the end of an Ogg file is told only to the packet. */
private const val TAIL = HEARD_RATE / 25 * 2
private const val WAIT_US = 10_000L

/** How many waits in a row with nothing made before the encoder is given up on. */
private const val MOST_WAITS = 500

/**
 * The WAV as Opus, about a tenth of its weight, or nothing where the device cannot make it: before
 * Android 10, without the codec, or when it fails.
 */
fun light(wav: ByteArray): ByteArray? {
    if (Build.VERSION.SDK_INT < Build.VERSION_CODES.Q) return null
    return runCatching {
        val file = File.createTempFile("said", ".ogg")
        try {
            encode(wav.copyOf(wav.size + TAIL), file)
            file.readBytes().takeIf { it.size < wav.size }
        } finally {
            file.delete()
        }
    }.getOrNull()
}

@RequiresApi(Build.VERSION_CODES.Q)
private fun encode(
    wav: ByteArray,
    into: File,
) {
    val format = MediaFormat.createAudioFormat(MediaFormat.MIMETYPE_AUDIO_OPUS, HEARD_RATE, 1)
    format.setInteger(MediaFormat.KEY_BIT_RATE, BIT_RATE)
    val codec = MediaCodec.createEncoderByType(MediaFormat.MIMETYPE_AUDIO_OPUS)
    try {
        codec.configure(format, null, null, MediaCodec.CONFIGURE_FLAG_ENCODE)
        codec.start()
        val muxer = MediaMuxer(into.path, MediaMuxer.OutputFormat.MUXER_OUTPUT_OGG)
        try {
            write(codec, wav, muxer)
            muxer.stop()
        } finally {
            muxer.release()
        }
    } finally {
        codec.release()
    }
}

private fun write(
    codec: MediaCodec,
    wav: ByteArray,
    muxer: MediaMuxer,
) {
    var at = WAV_HEADER
    var fed = false
    var track = 0
    var waits = 0
    val made = MediaCodec.BufferInfo()
    do {
        val free = if (fed) -1 else codec.dequeueInputBuffer(WAIT_US)
        if (free >= 0) {
            val buffer = checkNotNull(codec.getInputBuffer(free))
            val length = minOf(buffer.capacity(), wav.size - at)
            buffer.put(wav, at, length)
            val micros = (at - WAV_HEADER) / 2 * 1_000_000L / HEARD_RATE
            at += length
            fed = at == wav.size
            codec.queueInputBuffer(free, 0, length, micros, if (fed) MediaCodec.BUFFER_FLAG_END_OF_STREAM else 0)
        }
        val out = codec.dequeueOutputBuffer(made, WAIT_US)
        waits = if (out == MediaCodec.INFO_TRY_AGAIN_LATER) waits + 1 else 0
        check(waits < MOST_WAITS) { "the encoder stopped" }
        if (out == MediaCodec.INFO_OUTPUT_FORMAT_CHANGED) {
            track = muxer.addTrack(codec.outputFormat)
            muxer.start()
        } else if (out >= 0) {
            // The settings of the codec went to the muxer with the format.
            if (made.size > 0 && made.flags and MediaCodec.BUFFER_FLAG_CODEC_CONFIG == 0) {
                muxer.writeSampleData(track, checkNotNull(codec.getOutputBuffer(out)), made)
            }
            codec.releaseOutputBuffer(out, false)
        }
    } while (out < 0 || made.flags and MediaCodec.BUFFER_FLAG_END_OF_STREAM == 0)
}
