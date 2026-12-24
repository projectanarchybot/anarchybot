// What a try waits for and keeps, whether or not a screen of the app is there to be asked.
package anarchy.testing

import android.graphics.Bitmap
import android.os.SystemClock
import androidx.test.platform.app.InstrumentationRegistry
import java.io.File

internal const val PATIENCE_MS = 30_000L
internal const val LOOK_MS = 100L

/** What is written here comes back with the run. */
fun outputs(): File {
    val given = InstrumentationRegistry.getArguments().getString("additionalTestOutputDir")
    return File(
        given ?: InstrumentationRegistry
            .getInstrumentation()
            .targetContext.filesDir.path,
    ).apply { mkdirs() }
}

fun keep(
    name: String,
    image: Bitmap,
) = File(outputs(), "$name.png").outputStream().use { image.compress(Bitmap.CompressFormat.PNG, 100, it) }

/** What was on screen when a try gave up, which is gone by the time the run is over. */
internal fun stuck() = keep("stuck", InstrumentationRegistry.getInstrumentation().uiAutomation.takeScreenshot())

/** Not asked of Compose: with the app out of sight, its wait for a still screen has no end. */
fun until(
    otherwise: String,
    holds: () -> Boolean,
) {
    val end = SystemClock.uptimeMillis() + PATIENCE_MS
    while (!holds()) {
        if (SystemClock.uptimeMillis() >= end) {
            stuck()
            throw AssertionError(otherwise)
        }
        SystemClock.sleep(LOOK_MS)
    }
}
