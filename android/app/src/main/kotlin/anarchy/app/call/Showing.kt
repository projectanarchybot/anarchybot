// What the person shows in a call with the camera: looked at once a second and sent only when it
// changed, as web/src/calls/showing.ts. Nothing of it is written anywhere.
package anarchy.app.call

import android.graphics.Bitmap
import android.graphics.Matrix
import android.os.SystemClock
import androidx.camera.core.ImageAnalysis
import androidx.camera.core.ImageProxy
import androidx.core.graphics.scale
import java.io.ByteArrayOutputStream
import kotlin.math.abs
import kotlin.math.max
import kotlin.math.min

private const val LOOK_MS = 1_000L
private const val LONGEST_SIDE = 1280

/** What the server takes of one picture. */
private const val LARGEST_PICTURE = 400 * 1024

/** The picture as compared with the one sent before it. */
private const val COMPARED_WIDTH = 160
private const val COMPARED_HEIGHT = 90

/** A point changed this much is not the noise of a camera, and this many of them are a change. */
private const val CHANGED_BY = 24
private const val CHANGED_POINTS = 4

private const val QUALITY = 80
private const val QUALITY_STEP = 15

class Showing(
    private val send: (ByteArray) -> Unit,
) : ImageAnalysis.Analyzer {
    private var looked = 0L

    @Volatile private var sent: IntArray? = null

    /** The next look sends, changed or not: the other side may have lost the last one. */
    fun forget() {
        sent = null
    }

    override fun analyze(image: ImageProxy) {
        image.use {
            val now = SystemClock.elapsedRealtime()
            if (now - looked < LOOK_MS) return
            looked = now
            val picture = upright(it.toBitmap(), it.imageInfo.rotationDegrees)
            val seen = IntArray(COMPARED_WIDTH * COMPARED_HEIGHT)
            picture
                .scale(COMPARED_WIDTH, COMPARED_HEIGHT)
                .getPixels(seen, 0, COMPARED_WIDTH, 0, 0, COMPARED_WIDTH, COMPARED_HEIGHT)
            val before = sent
            if (before != null && !changed(before, seen)) return
            val jpeg = jpeg(picture) ?: return
            sent = seen
            send(jpeg)
        }
    }

    private fun upright(
        picture: Bitmap,
        degrees: Int,
    ): Bitmap {
        val scale = min(1f, LONGEST_SIDE.toFloat() / max(picture.width, picture.height))
        val turn =
            Matrix().apply {
                postScale(scale, scale)
                postRotate(degrees.toFloat())
            }
        return Bitmap.createBitmap(picture, 0, 0, picture.width, picture.height, turn, true)
    }

    /** As good as fits in what the server takes. */
    private fun jpeg(picture: Bitmap): ByteArray? {
        for (quality in QUALITY downTo 1 step QUALITY_STEP) {
            val bytes = ByteArrayOutputStream()
            picture.compress(Bitmap.CompressFormat.JPEG, quality, bytes)
            if (bytes.size() <= LARGEST_PICTURE) return bytes.toByteArray()
        }
        return null
    }

    /** The green of each point is near enough its brightness. */
    private fun changed(
        before: IntArray,
        now: IntArray,
    ): Boolean {
        var points = 0
        for (at in now.indices) {
            if (abs((now[at] shr 8 and 0xff) - (before[at] shr 8 and 0xff)) > CHANGED_BY && ++points >= CHANGED_POINTS) return true
        }
        return false
    }
}
