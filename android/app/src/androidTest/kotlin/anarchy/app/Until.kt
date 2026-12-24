package anarchy.app

import android.os.SystemClock
import org.junit.Assert.assertTrue

private const val PATIENCE_MS = 30_000L
private const val LOOK_MS = 100L

/** Not asked of Compose: with the app out of sight, its wait for a still screen has no end. */
internal fun until(
    otherwise: String,
    holds: () -> Boolean,
) {
    val end = SystemClock.uptimeMillis() + PATIENCE_MS
    while (!holds()) {
        assertTrue(otherwise, SystemClock.uptimeMillis() < end)
        SystemClock.sleep(LOOK_MS)
    }
}
